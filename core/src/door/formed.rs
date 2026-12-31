//! Whether the types in declarations meet the bounds of what they are made of: `struct A<T>(B<T>);` needs all that `B`
//! demands of `T`. rustc has this in `wfcheck.rs`.
use super::declared::Reader;
use super::judge::Judge;
use super::*;
use crate::lex::Token as _;
use derust_body::problem::{Problem, Wrong};

impl<'g> Judge<'g> {
    /// The bounds of an item, for what they are made of.
    fn clauses_formed(&mut self, own: &[Term], at: u32) {
        let g = self.g;
        let w = &g.terms;
        let may_be_vain = g.feature("trivial_bounds");
        for clause in own {
            let goal = g.as_written(*clause).erased;
            if !may_be_vain && self.is_vain(*clause) && !self.has_binder(at) {
                let error = self.unmet(goal, judge::Failure::No, at);
                self.tell(error);
                continue;
            }
            let inside = self.asker.terms.inside_for(goal);
            let parts = self.asker.terms.children(inside).to_vec();
            if let Kind::Trait(tr) = w.kind(inside) {
                let row = si::Items::trait_(g, tr).expect("each has a row");
                // Those that are said of `Self` alone come with the bound.
                for asked in row.clauses.iter().filter(|asked| !row.supers.contains(asked)) {
                    if inside == goal {
                        let asked = self.asker.instantiate(*asked, &parts);
                        self.demand(asked, at);
                    }
                }
            }
            if inside == goal {
                parts.iter().for_each(|part| self.demand_formed(*part, at));
            }
        }
    }
    /// Is there a `for<..>` in the header that goes on at `at`? Such a bound need not hold, and if it uses none of its
    /// lifetimes nothing of them is left in what was read.
    #[cold]
    fn has_binder(&self, at: u32) -> bool {
        let tok = |q: u32| self.g.tok(q);
        let is_header = |q: &u32| !matches!(tok(*q).kind(), k::LC | k::SEMI | k::EOF);
        (at..).take_while(is_header).any(|q| tok(q) == kw(s::FOR) && tok(q + 1) == k::LT)
    }
    /// `?Sized` is said of the item's own parameters, which are those from `outer` on.
    fn relaxed_formed(&mut self, header: &declared::Header, outer: usize, at: u32) {
        let w = &self.g.terms;
        let is_own = |ty: &Term| matches!(w.kind(*ty), Kind::Param(n) if n as usize >= outer);
        if header.relaxed.iter().all(is_own) || self.g.feature("more_maybe_bounds") {
            return;
        }
        self.tell(CompileError::new(at, "this relaxed bound is not permitted here"));
    }
    /// Of the attributes only a few may stand before a parameter.
    fn attributes_of_params(&mut self, fun: &Func) {
        let g = self.g;
        let (mut q, end) = (fun.sig + 1, fun.sig + g.tok(fun.sig).payload());
        while q < end {
            let Some(behind) = g.behind_attribute(q) else {
                q = g.behind_tree(q);
                continue;
            };
            let name = g.tok(q + 2);
            // One like `#[clippy::name]` is for others.
            if name.kind() == k::IDENT && g.tok(q + 3) != k::PATH {
                let msg = match g.name(name.payload()) {
                    "allow" | "cfg" | "cfg_attr" | "deny" | "expect" | "forbid" | "warn" => None,
                    "doc" => Some("documentation comments cannot be applied to function parameters".to_string()),
                    name if crate::attr::is_of_language(name) => Some(
                        "allow, cfg, cfg_attr, deny, expect, forbid, and warn are the only allowed built-in attributes in \
                         function parameters"
                            .to_string(),
                    ),
                    name => Some(format!("cannot find attribute `{name}` in this scope")),
                };
                if let Some(msg) = msg {
                    self.tell(CompileError::new(q, msg));
                }
            }
            q = behind;
        }
    }
    /// The parameters of a fn without a body are names and no patterns.
    fn params_named(&mut self, fun: &Func) {
        let g = self.g;
        let patterns = g.param_patterns(fun.sig).unwrap_or_default();
        // Until edition 2018 a trait may say only the type of a parameter. What a macro has written has its edition.
        let must_be_named = |pattern: &&std::ops::Range<u32>| {
            let of_old_trait = fun.of_trait().is_some()
                && [pattern.start - 1, pattern.start].iter().any(|q| g.edition_of(*q) == "2015");
            pattern.is_empty() && !of_old_trait && g.tok(pattern.start) != k::DOT2
        };
        if let Some(unnamed) = patterns.iter().find(must_be_named) {
            let msg = "expected one of `:`, `@`, or `|` behind the name of a parameter";
            self.tell(CompileError::new(unnamed.start, msg));
        }
        if fun.vari && !fun.cabi && !fun.has_body() {
            let at = g.fn_word(fun).unwrap_or(fun.sig);
            let msg = "C-variadic functions with the \"Rust\" calling convention are not supported";
            self.tell(CompileError::new(at, msg).with_code(45));
        }
        if fun.vari && (fun.has_body() || fun.of_trait().is_some()) {
            if let Some(unnamed) = patterns.last().filter(|pattern| pattern.is_empty()) {
                self.tell(CompileError::new(unnamed.start, "missing pattern for `...` argument"));
            }
            if fun.asyn {
                self.tell(CompileError::new(fun.sig, "functions cannot be both `async` and C-variadic"));
            }
            if fun.konst && !g.writes("const_c_variadic") {
                let msg = "c-variadic const function definitions are unstable";
                self.tell(CompileError::new(fun.sig, msg).with_code(658));
            }
        }
        if fun.has_body() {
            return;
        }
        for pattern in patterns.into_iter().filter(|pattern| !pattern.is_empty()) {
            let is_mut = g.tok(pattern.start) == kw(s::MUT);
            let is_name = pattern.len() == 1 + usize::from(is_mut);
            if is_name && is_mut {
                let msg = "patterns aren't allowed in functions without bodies";
                crate::fx::denied::found(g, pattern.start, crate::lint::l::patterns_in_fns_without_body, msg);
            } else if !is_name && g.tok(pattern.end - 1) != kw(s::SELF) {
                let msg = "patterns aren't allowed in functions without bodies";
                self.tell(CompileError::new(pattern.start, msg).with_code(642));
            }
        }
    }
    /// `extern "rust-call" fn f(self, all: (A, B))`
    fn takes_tuple(&mut self, fun: &Func, read: &declared::Signature) {
        let g = self.g;
        let w = &g.terms;
        let Kind::FnPointer(header, _) = w.kind(read.pointer) else { return };
        if header.abi != Abi::RUST_CALL {
            return;
        }
        let (_, parts) = read.parts.split_last().expect("the result comes last");
        let msg = "functions with the \"rust-call\" ABI must take a single non-self tuple argument";
        let (Some(last), true) = (parts.last(), parts.len() == 1 + usize::from(fun.has_self)) else {
            return self.tell(CompileError::new(fun.sig - 1, msg));
        };
        if let Some(tuple) = g.lang_trait(La::TUPLE) {
            let goal = w.make(Kind::Trait(ids::TraitId(tuple.bits())), &[*last]);
            if self.fails(goal).is_some() {
                self.tell(CompileError::new(fun.sig - 1, msg).with_code(277));
            }
        }
    }
    /// The type at `at` must have a size.
    fn demand_sized(&mut self, ty: Term, at: u32) {
        let goal = self.g.is_sized(ty);
        self.demand(goal.expect("the trait `Sized`").erased, at);
    }
    pub fn type_formed(&mut self, a: AdtId) {
        let g = self.g;
        let x = &g.adts[a];
        let list = x.gt & !GC;
        if list != 0 && (list..g.end_of_list(list)).any(|q| g.tok(q) == k::EQ) {
            for n in 0..g.head_of_type(a).kinds.len() as u32 {
                self.look(x.tok, |_| _ = Door::default_of(g, Defaults::Adt(ids::AdtId(a.bits())), n));
            }
        }
        self.look(x.tok, |judge| {
            let (header, fields) = g.header_of_type(a);
            let mut said = g.schemes(&header.clauses);
            g.sized_params(&header.kinds, g.relaxed_type(a), &mut said);
            judge.assume(&header.kinds, said);
            judge.clauses_formed(&header.clauses, x.tok);
            judge.bounds_differ(header, &header.clauses, ((x.gt | x.lt) & !GC).max(1));
            judge.relaxed_formed(header, 0, x.tok);
            let last = fields.len().wrapping_sub(1);
            for (i, (ty, row)) in fields.iter().zip(g.fields.slice(x.f0, x.nf as usize)).enumerate() {
                let ty = g.as_written(*ty).erased;
                judge.demand_formed(ty, row.tok);
                let may_lack_size = i == last && !x.is_enum() && x.repr & crate::attr::UNION == 0;
                if !may_lack_size {
                    judge.demand_sized(ty, row.tok);
                }
            }
        });
    }
    /// The signature of a fn, which stands in a trait, an impl or neither.
    pub fn fn_formed(&mut self, f: FnId) {
        let g = self.g;
        let fun = &g.fns[f];
        if !g.has_text(f) {
            return;
        }
        self.look(fun.sig, |judge| {
            let read = g.signature_of_fn(f);
            let around = match (fun.of_trait(), fun.imp.get()) {
                (Some(tr), _) => &g.header_of_trait(tr).clauses[..],
                (None, Some(id)) => &g.header_of_impl(id).clauses[..],
                (None, None) => &[],
            };
            let own: Vec<Term> =
                read.header.clauses.iter().filter(|clause| !around.contains(clause)).copied().collect();
            // Most fns have only types that are right by themselves, and no bounds of their own.
            let are_sized = fun.of_trait().is_none() && g.relaxed_params(f) == 0;
            let asks_nothing = own.is_empty()
                && !g.rust_call(fun)
                && read.parts.iter().all(|ty| judge.asker.asks_nothing(*ty, are_sized));
            if !asks_nothing {
                let mut said = g.schemes(&read.header.clauses);
                if let Some((_, goal)) = fun.of_trait().and_then(|tr| g.header_of_trait(tr).of) {
                    said.push(g.as_written(goal));
                }
                g.sized_params(&read.header.kinds, g.relaxed_params(f), &mut said);
                judge.assume(&read.header.kinds, said);
            }
            judge.clauses_formed(&own, fun.sig - 1);
            if own.len() > 1 {
                let list = g.own_list_of_fn(fun);
                judge.bounds_differ(&read.header, &own, if list == 0 { fun.sig } else { list });
            }
            let outer = match (fun.of_trait(), fun.imp.get()) {
                (Some(tr), _) => g.header_of_trait(tr).kinds.len(),
                (None, Some(id)) => g.header_of_impl(id).kinds.len(),
                (None, None) => 0,
            };
            judge.relaxed_formed(&read.header, outer, fun.sig - 1);
            judge.params_named(fun);
            judge.attributes_of_params(fun);
            judge.takes_tuple(fun, read);
            if asks_nothing {
                return;
            }
            for (i, ty) in read.parts.iter().copied().enumerate() {
                if judge.asker.asks_nothing(ty, are_sized) {
                    continue;
                }
                // An `impl Trait` in a trait is looked at where an impl gives it.
                if judge.has_unnamed(ty) {
                    continue;
                }
                let at = crate::spans::sig_type(g, fun.sig, i as u32);
                judge.demand_formed(ty, at);
                if fun.has_body() && !g.feat(Feature::UnsizedFnParams) {
                    judge.demand_sized(ty, at);
                }
            }
        });
    }
    /// The header of an impl.
    pub fn impl_formed(&mut self, im: &Impl) {
        let g = self.g;
        let Some(id) = im.written.get() else { return };
        self.look(im.ty_tok, |judge| {
            let header = g.header_of_impl(id);
            let me = header.me.expect("an impl is for a type");
            let mut said = g.schemes(&header.clauses);
            g.sized_by_header(header, &mut said);
            judge.assume(&header.kinds, said);
            judge.clauses_formed(&header.clauses, im.ty_tok);
            if im.for_tok != 0 {
                judge.bounds_differ(header, &header.clauses, ((im.gt | im.lt) & !GC).max(1));
            }
            let parts = match header.of {
                Some((_, goal)) => g.terms.children(goal).to_vec(),
                None => vec![me],
            };
            for (i, part) in parts.into_iter().enumerate() {
                let at = if i == 0 && im.for_tok != 0 { im.for_tok + 1 } else { im.ty_tok };
                judge.demand_formed(g.as_written(part).erased, at);
            }
        });
    }
    pub fn trait_formed(&mut self, tr: TraitId) {
        let g = self.g;
        let x = &g.traits[tr];
        for n in 1..x.np {
            self.look(x.tok, |_| _ = Door::default_of(g, Defaults::Trait(ids::TraitId(tr.bits())), n));
        }
        self.look(x.tok, |judge| {
            let header = g.header_of_trait(tr);
            let row = si::Items::trait_(g, ids::TraitId(tr.bits())).expect("each has a row");
            let mut said = row.clauses.clone();
            said.push(g.as_written(header.of.expect("a trait has one").1));
            judge.assume(&header.kinds, said);
            judge.clauses_formed(&header.clauses, x.tok);
            judge.relaxed_formed(header, 1, x.tok);
        });
        for it in x.t0.run(x.nt).filter(|it| g.atys[*it].name != s::IMPL) {
            self.look(g.atys[it].tok, |judge| judge.item_formed(tr, it));
        }
    }
    /// An associated type of a trait: its bounds, and whether its default keeps them.
    fn item_formed(&mut self, tr: TraitId, it: ATyId) {
        let g = self.g;
        let at = g.atys[it].tok;
        let around = g.header_of_trait(tr);
        let read = declared::read_or_fail(Reader::new(g).of_item(it, around));
        let row = si::Items::assoc(g, ids::AssocId(it.bits())).expect("a trait has it");
        let of = si::Items::trait_(g, ids::TraitId(tr.bits())).expect("each has a row");
        let mut said = of.clauses.clone();
        said.push(g.as_written(around.of.expect("a trait has one").1));
        said.extend(&row.clauses);
        self.assume(&read.header.kinds, said);
        self.clauses_formed(&read.needs, at);
        self.clauses_formed(&read.bounds, at);
        let Some(value) = read.value else { return };
        let value = g.as_written(value).erased;
        if let Some(leak) = g.leak_of_trait(tr, value, at) {
            self.tell(leak)
        }
        self.demand_formed(value, at);
        let own = g.declared_args(&read.header.kinds);
        let me = g.terms.make(Kind::Assoc(ids::AssocId(it.bits())), &own);
        for clause in row.bounds.iter().chain(&row.inner_bounds) {
            let goal = self.asker.terms.map(clause.erased, &mut |_, part, _| (part == me).then_some(value));
            self.demand(goal, at);
        }
    }
    /// `Drop` is for all values of a type or for none: its impl may demand no more than the type itself does.
    pub fn drop_fits(&mut self, id: TImplId) {
        let g = self.g;
        let im = &g.timpls[id];
        let Some(written) = im.written.get().filter(|_| im.tr == DROP && !im.neg) else { return };
        let Some(a) = crate::impls::adt_no(g, im.args) else { return };
        self.look(im.tok, |judge| {
            let w = &g.terms;
            let of_impl = g.header_of_impl(written);
            let header = g.head_of_type(a);
            let mut said = g.schemes(&header.clauses);
            g.sized_params(&header.kinds, g.relaxed_type(a), &mut said);
            judge.assume(&header.kinds, said);
            // Each parameter of the impl is one of the type.
            let given = w.children(of_impl.me.expect("an impl is for a type"));
            let as_the_type_has_it = |n: usize| {
                let own = [Kind::Param(n as u32), Kind::Named(n as u32)];
                let place = given.iter().position(|arg| own.contains(&w.kind(*arg)));
                place.map(|place| match header.kinds[place] {
                    ParamKind::Lifetime => w.erased(),
                    _ => w.make(Kind::Param(place as u32), &[]),
                })
            };
            let Some(args) = (0..of_impl.kinds.len()).map(as_the_type_has_it).collect::<Option<Vec<_>>>() else {
                return;
            };
            let as_written: Vec<Term> = (0..of_impl.kinds.len() as u32)
                .map(|n| {
                    let own = [Kind::Param(n), Kind::Named(n)];
                    let place = given.iter().position(|arg| own.contains(&w.kind(*arg))).expect("it was just found");
                    match header.kinds[place] {
                        ParamKind::Lifetime => w.make(Kind::Named(place as u32), &[]),
                        _ => w.make(Kind::Param(place as u32), &[]),
                    }
                })
                .collect();
            let x = g.impl_at(written);
            let list = ((x.gt | x.lt) & !GC).max(1);
            judge.lifetimes_of_drop_fit(of_impl, header, &g.header_of_type(a).1, &as_written, a, (im.tok, list));
            for clause in g.schemes(&of_impl.clauses) {
                let goal = judge.asker.instantiate(clause, &args);
                if judge.fails(goal).is_some() {
                    let parts = judge.asker.terms.children(judge.asker.terms.inside_for(goal)).to_vec();
                    let names: Vec<String> = parts.iter().map(|part| judge.name_of(*part)).collect();
                    let bound = match (judge.asker.terms.kind(judge.asker.terms.inside_for(goal)), &names[..]) {
                        (Kind::Trait(tr), [me, args @ ..]) => judge.bound_text(tr, me, args),
                        _ => names.join(" == "),
                    };
                    let kind = crate::wording::adt_kind(&g.adts[a]);
                    let msg = format!("`Drop` impl requires `{bound}` but the {kind} it is implemented for does not");
                    judge.tell(CompileError::new(im.tok, msg).with_code(367));
                }
            }
        });
    }
    /// What `#[derive]` makes asks each field for the trait, and the type for what is above that.
    pub fn derive_fits(&mut self, id: TImplId) {
        let g = self.g;
        let im = &g.timpls[id];
        if im.written.get().is_some() || im.neg {
            return;
        }
        let Some(a) = crate::impls::adt_no(g, g.trargs(im.tr, &im.args)[0]) else { return };
        let x = &g.adts[a];
        self.look(x.tok, |judge| {
            let (kinds, head, said) = g.said_by_impl(id);
            judge.assume(&kinds, said);
            let args = g.terms.children(head.erased).to_vec();
            let row = si::Items::trait_(g, ids::TraitId(im.tr.bits())).expect("each has a row");
            for clause in &row.clauses {
                let goal = judge.asker.instantiate(*clause, &args);
                judge.demand(goal, x.tok - 1);
            }
            if x.is_enum() && g.traits[im.tr].is(La::DEFAULT) {
                return;
            }
            let fields = &g.header_of_type(a).1;
            for (ty, row) in fields.iter().zip(g.fields.slice(x.f0, x.nf as usize)) {
                let ty = g.as_written(*ty).erased;
                let goal = Kind::Trait(ids::TraitId(im.tr.bits()));
                let goal = judge.asker.terms.make(goal, &vec![ty; args.len()]);
                if judge.fails(goal).is_none() {
                    continue;
                }
                if g.traits[im.tr].is(La::EQ) {
                    let msg = format!("binary operation `==` cannot be applied to type `{}`", judge.name_of(ty));
                    judge.tell(CompileError::new(row.tok, msg).with_code(369));
                } else {
                    judge.demand(goal, row.tok);
                }
            }
        });
    }
    /// What an alias stands for is not looked at, as with rustc, but for objects, and that it uses its parameters.
    pub fn alias_formed(&mut self, a: AliasId) {
        let g = self.g;
        let x = &g.aliases[a];
        self.look(x.tok, |judge| {
            // What is wrong with its text is told where that is read; a constant in it may be one that nobody needs.
            let (header, ty, _) = match guard(|| Reader::new(g).of_alias(a)) {
                Ok(Ok(read)) => read,
                Ok(Err((Problem::Wrong(Wrong::Syntax), at))) => {
                    return judge.tell(CompileError::new(at, Wrong::Syntax.words()));
                }
                _ => return,
            };
            judge.objects_told(ty, x.tok);
            let w = &g.terms;
            let mut used = vec![];
            judge.asker.terms.visit(ty, &mut |part| {
                if let Kind::Param(n) | Kind::Named(n) = w.kind(part) {
                    used.push(n)
                }
                true
            });
            // A constant may be named in an expression, which only its value is left of.
            let is_unused = |(n, kind): &(u32, &ParamKind)| **kind == ParamKind::Type && !used.contains(n);
            if let Some((n, _)) = (0..).zip(&header.kinds).find(is_unused) {
                let list = (x.gt | x.lt) & !GC;
                let named = header.names.iter().find(|name| matches!(name.2, BodyDef::Param(of) if of == n));
                let name = named.map_or("", |name| Door::text(g, name.1));
                judge.tell(CompileError::new(list + 1, format!("type parameter `{name}` is never used")).with_code(91));
            }
        });
    }
    /// What constant parameters are if they are left out must be worked out, whoever leaves them out.
    fn const_defaults_formed(&mut self, of: Defaults, kinds: &[ParamKind], at: u32) {
        for (n, _) in (0..).zip(kinds).filter(|(_, kind)| **kind == ParamKind::Const) {
            self.look(at, |judge| {
                declared::read_or_fail(Reader::new(judge.g).default_of(of, n));
            })
        }
    }
    /// The types of the constant parameters in this list, as the marks of its place say that there are some.
    fn const_params_formed(&mut self, module: ModId, own: u32, header: impl FnOnce() -> &'g declared::Header) {
        let g = self.g;
        if own & GC == 0 {
            return;
        }
        let at = own & !GC;
        self.look(at, |judge| {
            let w = &g.terms;
            let has_types = ["adt_const_params", "unsized_const_params", "min_adt_const_params"].iter().any(|f| g.feature(f));
            for param in declared::read_or_fail(Reader::new(g).consts_among(header(), module, &[own])) {
                let ty = param.ty;
                let mut has_params = false;
                judge.asker.terms.visit(ty, &mut |part| {
                    has_params |= matches!(w.kind(part), Kind::Param(_));
                    !has_params
                });
                let what = match w.kind(ty) {
                    _ if has_params && !g.feature("generic_const_parameter_types") => {
                        let msg = "the type of const parameters must not depend on other generic parameters";
                        judge.tell(CompileError::new(at, msg).with_code(770));
                        continue;
                    }
                    Kind::Primitive(Primitive::F16 | Primitive::F32 | Primitive::F64 | Primitive::F128) if has_types => {
                        let msg = format!("`{}` can't be used as a const parameter type", judge.name_of(ty));
                        judge.tell(CompileError::new(at, msg).with_code(741));
                        continue;
                    }
                    Kind::Primitive(
                        Primitive::Str | Primitive::Never | Primitive::F16 | Primitive::F32 | Primitive::F64 | Primitive::F128,
                    ) => format!("`{}` is", judge.name_of(ty)),
                    Kind::Primitive(_) | Kind::Error => continue,
                    Kind::FnPointer(..) => "using function pointers as const generic parameters is".into(),
                    Kind::Pointer(_) => "using raw pointers as const generic parameters is".into(),
                    _ if has_types => continue,
                    _ => format!("`{}` is", judge.name_of(ty)),
                };
                let msg = if what.starts_with('`') {
                    format!("{what} forbidden as the type of a const generic parameter")
                } else {
                    format!("{what} forbidden")
                };
                judge.tell(CompileError::new(at, msg));
            }
        });
    }
    /// The type of a constant or static.
    pub fn const_formed(&mut self, c: ConstId) {
        let g = self.g;
        let x = &g.consts[c];
        self.look(x.tok, |judge| {
            let mut reader = Reader::new(g);
            let header = declared::read_or_fail(reader.around_const(c));
            let mut said = g.schemes(&header.clauses);
            g.sized_by_header(&header, &mut said);
            if x.home.as_trait().is_some() {
                // `Self` has a size only if the trait says so.
                let of_self = g.is_sized(g.terms.make(Kind::Param(0), &[]));
                said.retain(|scheme| Some(scheme) != of_self.as_ref());
                said.extend(header.of.map(|of| g.as_written(of.1)));
            }
            judge.assume(&header.kinds, said);
            let ty = declared::read_or_fail(reader.type_of_const(&header, x.module, x.tok + 1));
            // What is wrong in the type itself may have been noted just now.
            if g.is_wrong_within(x.tok..g.skip_ty(x.tok + 1)) {
                return;
            }
            judge.demand_formed(g.as_written(ty).erased, x.tok + 1);
        });
    }
}

/// What is looked at of a declaration, by its number among all of the crate. The errors come in this order.
#[derive(Clone, Copy)]
enum Look {
    Type,
    Trait,
    ImplHeader,
    Impl,
    Fn,
    Const,
    Alias,
    ConstsOfType,
    ConstsOfImpl,
    ConstsOfTrait,
    ConstsOfFn,
}
impl G {
    /// Was something wrong found in what this impl is of and for?
    pub fn has_wrong_header(&self, id: TImplId) -> bool {
        self.broken.peek() && {
            let at = self.timpls[id].tok;
            let begins = (1..at).rev().find(|q| self.tok(*q) == kw(s::IMPL)).unwrap_or(at);
            let is_end = |q: &u32| matches!(self.tok(*q).kind(), k::LC | k::SEMI | k::EOF);
            self.is_wrong_within(begins..(at..).find(is_end).unwrap_or(at))
        }
    }
}
impl<'g> Judge<'g> {
    fn look_at(&mut self, what: Look, n: usize) {
        let g = self.g;
        match what {
            Look::Type => self.type_formed(AdtId::new(n)),
            Look::Trait => self.trait_formed(TraitId::new(n)),
            Look::ImplHeader => self.impl_formed(&g.impls.all()[n]),
            Look::Impl => {
                let id = TImplId::new(n);
                // One that may not be there at all, as neither trait nor type are of this crate, is told as that only.
                if g.has_wrong_header(id) {
                    return;
                }
                self.impl_fits(id);
                self.derive_fits(id);
                self.drop_fits(id);
            }
            Look::Fn => self.fn_formed(FnId::new(n)),
            Look::Const => {
                let x = &g.consts[ConstId::new(n)];
                if x.tok != 0 && !x.is_promoted() && g.tok(x.tok) == k::COLON && !g.is_wrong_within(x.tok..g.skip_ty(x.tok + 1)) {
                    self.const_formed(ConstId::new(n))
                }
            }
            Look::Alias => self.alias_formed(AliasId::new(n)),
            Look::ConstsOfType => {
                let a = AdtId::new(n);
                let x = &g.adts[a];
                self.const_params_formed(x.module, x.gt, || g.head_of_type(a));
                if x.gt & GC != 0 {
                    self.const_defaults_formed(Defaults::Adt(ids::AdtId(a.bits())), &g.kinds_of_type(a), x.gt & !GC);
                }
            }
            Look::ConstsOfImpl => {
                let im = &g.impls.all()[n];
                self.const_params_formed(im.module, im.gt, || g.header_of_impl(g.base.impls.nth(n as u32)))
            }
            Look::ConstsOfTrait => {
                let tr = TraitId::new(n);
                let x = &g.traits[tr];
                self.const_params_formed(x.module, x.gt, || g.header_of_trait(tr))
            }
            Look::ConstsOfFn => {
                let f = FnId::new(n);
                let x = &g.fns[f];
                if x.gt & GC != 0 && g.has_text(f) {
                    self.const_params_formed(x.module, x.gt, || &g.signature_of_fn(f).header)
                }
            }
        }
    }
}

impl G {
    /// All that the crate declares, looked at by the rules of `fits.rs` and of this file. Each declaration is judged for
    /// itself, so several threads share them.
    /// Is something in this type wrong, which was told?
    pub fn has_error(&self, ty: Ty) -> bool {
        self.terms.has(ty.term(), derust_traits::term::Flags::ERROR)
    }
    /// What is wrong with the declaration of this type alone.
    #[cold]
    pub fn wrong_type(&self, a: AdtId) -> Vec<CompileError> {
        let mut judge = Judge::new(self);
        judge.look_at(Look::Type, a.row());
        judge.wrong
    }
    pub fn wrong_declarations(&self, threads: usize) -> Vec<CompileError> {
        /// So many are taken at once.
        const SHARE: usize = 32;
        let types = self.base.adts.row()..self.adts.len();
        let traits = self.base.traits.max(NBT).row()..self.traits.len();
        let impls = 0..self.impls.all().len();
        let fns = self.base.fns.max(NBF).row()..self.fns.len();
        // Constants among the parameters come last, of all that has some.
        let all = [
            (Look::Type, types.clone()),
            (Look::Trait, traits.clone()),
            (Look::ImplHeader, impls.clone()),
            (Look::Impl, self.base.timpls.row()..self.timpls.len()),
            (Look::Fn, fns.clone()),
            (Look::Const, self.base.consts.row()..self.consts.len()),
            (Look::Alias, self.base.aliases.row()..self.aliases.len()),
            (Look::ConstsOfType, types),
            (Look::ConstsOfImpl, impls),
            (Look::ConstsOfTrait, traits),
            (Look::ConstsOfFn, fns),
        ];
        let shares: Vec<_> = all
            .iter()
            .flat_map(|(what, all)| all.clone().step_by(SHARE).map(|n| (*what, n..all.end.min(n + SHARE))))
            .collect();
        let found = crate::par::map(threads, shares.len(), |_| Judge::new(self), |judge, i| {
            let (what, share) = shares[i].clone();
            share.for_each(|n| judge.look_at(what, n));
            std::mem::take(&mut judge.wrong)
        });
        let mut judge = Judge::new(self);
        found.into_iter().flatten().for_each(|error| judge.tell(error));
        judge.wrong.extend(self.wrong_names());
        judge.wrong
    }
}
