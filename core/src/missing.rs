//! What is said of a path that leads nowhere. It is walked once more, to find which of its names is the wrong one and
//! where rustc looked for it.
use super::*;

/// What a name that is found nowhere is outside of the item or the constant that it is in.
enum Outside {
    Variable,
    Parameter,
}

/// The code of the error that there is no `what`.
/// `is_type`: there is a type of that name.
fn code_of(what: &str, is_type: bool) -> u16 {
    match what {
        _ if is_type && (what.starts_with("function") || what == "value") => 423,
        "struct, variant or union type" => 422,
        "tuple struct or tuple variant" | "unit struct, unit variant or constant" => 531,
        _ => 425,
    }
}

impl Fx<'_> {
    /// Fails: nothing is there for the path that begins at `start`, where a `what` is needed.
    #[cold]
    pub(super) fn not_found(&mut self, start: u32, what: &str) -> ! {
        let g = self.g;
        // An argument could be a type or a constant: then rustc tells of a type.
        let what = if what == "value" && self.is_argument(start) {
            "type"
        } else {
            what
        };
        if g.tok(start) == k::LT && g.tok(g.skip_angles(start)) == k::PATH && what != "type" {
            // `<T>::name`
            let q = g.skip_angles(start) + 1;
            let ty = self.sh(self.pty);
            if g.tok(q).kind() == k::IDENT && ty != Ty::NONE {
                self.none_in_type(ty, self.tn(ty), q, what);
            }
        }
        let mut q = start + (g.tok(start) == k::PATH) as u32;
        let word = |q: u32| matches!(g.tok(q).kind(), k::IDENT | k::MACID | k::KW);
        if !word(q) {
            fail(start, format!("cannot find {what} `{}` in this scope", g.name(self.last_name(start))));
        }
        let mut found = self.first_of_path(q);
        let mut parent = Def::NONE;
        loop {
            let last = !(g.tok(q + 1) == k::PATH && word(q + 2));
            let name = g.name(g.tok(q).payload());
            if last || found.is_none() {
                // `name::<T>::other`
                let has_more =
                    || g.tok(q + 1) == k::PATH && g.tok(q + 2) == k::LT && g.tok(g.skip_angles(q + 2)) == k::PATH;
                if last && found.is_some() && has_more() {
                    // `name::<T>::other`
                    let ty = crate::wording::if_any(self.sh(self.pty)).filter(|ty| self.adt_of(*ty).is_some());
                    let next = g.skip_angles(q + 2) + 1;
                    let is_next = g.tok(next).kind() == k::IDENT && g.tok(next + 1) != k::PATH;
                    if let Some(ty) = ty.filter(|_| dk(found) == d::TYPE && is_next && what != "type") {
                        self.none_in_type(ty, self.tn(ty), next, what);
                    }
                }
                let last = last && !has_more();
                // A crate may be called `usize`, which is a type all the same.
                let is_type = q == start && crate::lookup::prim(g.tok(q).payload()).is_some();
                if is_type && last && g.tok(q + 1) == k::LT {
                    fail(q + 2, format!("type arguments are not allowed on builtin type `{name}`"));
                }
                if last && what == "type" && matches!(dk(found), d::MOD | d::VARIANT) && !is_type {
                    self.found_no_type(found, start, q);
                }
                if parent.is_none() {
                    let is_next = !last && word(q + 2) && !(g.tok(q + 3) == k::PATH && word(q + 4));
                    if let Some(ty) = self.named_type(q).filter(|_| is_next && what != "type") {
                        // `T::name`
                        self.none_in_type(ty, self.tn(ty), q + 2, what);
                    }
                    self.nowhere(q, name, if last { Some(what) } else { None });
                }
                if last {
                    self.no_member_of(parent, q, name, what);
                }
                if dk(parent) == d::TYPE {
                    self.no_type_in(parent.ty(), q, name);
                }
                let place = match dk(parent) {
                    d::MOD if g.modules[di(parent)].parent == 0 && self.starts_with_crate(start) => {
                        "the crate root".to_string()
                    }
                    _ => format!("`{}`", g.name(g.tok(q - 2).payload())),
                };
                CompileError::new(q, format!("cannot find `{name}` in {place}"))
                    .with_code(433)
                    .raise();
            }
            parent = found;
            q += 2;
            found = self.step_into(parent, g.tok(q).payload());
        }
    }
    /// Fails if a generic argument at `start`, where a type has to be, is the path of a variant.
    #[cold]
    pub(super) fn variant_for_type(&self, start: u32) {
        let g = self.g;
        let (mut q, mut found) = (start, self.first_of_path(start));
        while g.tok(q + 1) == k::PATH && g.tok(q + 2).kind() == k::IDENT {
            q += 2;
            let name = g.tok(q).payload();
            let of = (dk(found) == d::TYPE).then(|| g.adt(found.ty())).flatten();
            let mut variants = of.into_iter().flat_map(|of| of.variants..of.variants + of.nvariants);
            found = match variants.find(|v| g.variants[*v as usize].name == name) {
                Some(variant) => mkdef(d::VARIANT, variant),
                None => self.step_into(found, name),
            };
        }
        if dk(found) == d::VARIANT {
            self.found_no_type(found, start, q);
        }
    }
    /// Fails: what the path from `start` to `q` names is a module or a variant, and no type.
    #[cold]
    fn found_no_type(&self, found: Def, start: u32, q: u32) -> ! {
        let kind = if dk(found) == d::MOD { "module" } else { "variant" };
        let path = self.path_text(start, q + 1);
        let e = CompileError::new(start, format!("expected type, found {kind} `{path}`"))
            .marking(crate::marks::Extent::UpTo(q + 1));
        if kind == "module" {
            e.raise();
        }
        let of = &self.g.adts[self.g.variants[di(found)].adt];
        let enum_path = self.g.item_path(of.module, of.tok, of.name);
        let own = enum_path.split_once("::").filter(|_| self.g.own(of.tok));
        let with = own.map_or(enum_path.clone(), |(_, path)| format!("crate::{path}"));
        let way = crate::fail::Edit { from: start, to: q + 1, is_behind: false, with };
        e.remark(crate::fail::Remark {
            level: "help",
            text: "try using the variant's enum".into(),
            ways: vec![vec![way]],
            applicability: crate::fail::Applicability::MachineApplicable,
            ..crate::fail::Remark::default()
        })
        .raise()
    }
    /// Fails: `found`, which the path from `start` leads to, has generic arguments and a name behind them, but is no
    /// type.
    #[cold]
    pub(super) fn no_type_for_arguments(&mut self, start: u32, found: Def) -> ! {
        if found.is_none() {
            self.not_found(start, "type");
        }
        fail(start, "generic arguments on something that is not a type")
    }
    /// Fails: `name` at `q` leads nowhere from the type `ty`, and which trait is meant is not said.
    fn no_type_in(&self, ty: Ty, q: u32, name: &str) -> ! {
        let g = self.g;
        let Some(of) = self.adt_of(ty).map(|a| &g.adts[a]).filter(|of| of.is_enum()) else {
            let error = CompileError::new(self.path_begin(q), "ambiguous associated type");
            error.with_code(223).marking(crate::marks::Extent::UpTo(q + 1)).raise()
        };
        let own_name = g.name(of.name);
        let mut variants = (of.variants..of.variants + of.nvariants).map(|v| &g.variants[v as usize]);
        if variants.any(|variant| g.name(variant.name) == name) {
            let text = format!("cannot find module `{name}` in `{own_name}`");
            let label = format!("`{name}` is a variant, not a module");
            CompileError::new(q, text).with_code(433).label(label).raise()
        }
        let text = format!("no variant named `{name}` found for enum `{}`", self.open_name(ty));
        let error = CompileError::new(q, text).with_code(599);
        self.with_similar_variant(ty, q, true, error).raise()
    }
    /// Is the path from `start` a generic argument alone?
    fn is_argument(&self, start: u32) -> bool {
        let g = self.g;
        let mut end = start;
        while g.tok(end) == k::PATH || g.tok(end + 1) == k::PATH {
            end += 1;
        }
        let behind = g.tok(end + 1);
        match g.tok(start - 1) {
            k::LT => matches!(behind, k::GT | k::SHR | k::COMMA),
            k::COMMA => matches!(behind, k::GT | k::SHR),
            _ => false,
        }
    }
    fn starts_with_crate(&self, start: u32) -> bool {
        self.g.tok(start) == kw(s::CRATE)
    }
    fn first_of_path(&self, q: u32) -> Def {
        let g = self.g;
        let module = |m: u32| mkdef(d::MOD, m);
        match g.tok(q).payload() {
            s::CRATE => module(g.root.peek()),
            s::SELF => module(self.outer_module(self.module)),
            s::SUPER => module(g.modules[self.outer_module(self.module) as usize].parent),
            s::SELFTY if self.self_ty != Ty::NONE => {
                self.adt_of(self.self_ty).map_or(Def::NONE, |a| g.adts[a].ty.def())
            }
            sym => match self.scoped(self.module, sym, 0) {
                Def::NONE if prim(sym).is_some() => prim(sym),
                Def::NONE => g.outside(self.module, sym),
                found => found,
            },
        }
    }
    /// The type that `Self` is, or the parameter with the name at `q`.
    fn named_type(&self, q: u32) -> Option<Ty> {
        if self.g.tok(q) == kw(s::SELFTY) {
            return crate::wording::if_any(self.self_ty);
        }
        let name = self.g.tok(q).payload();
        let param = self.psc.iter().rev().find(|param| param.0 == name)?;
        Some(param.1).filter(|ty| self.is_type_param(*ty))
    }
    /// What the path `start..end` names among the types and modules, or `Def::NONE`.
    pub(super) fn path_as_type(&self, start: u32, end: u32) -> Def {
        let first = start + (self.g.tok(start) == k::PATH) as u32;
        let rest = (first + 2..end).step_by(2);
        rest.fold(self.first_of_path(first), |found, q| self.step_into(found, self.g.tok(q).payload()))
    }
    /// Fails: `Self` at `q` is used as a value or as a pattern with parentheses, and has braces or variants.
    #[cold]
    pub(super) fn no_constructor_of_self(&self, q: u32) -> ! {
        let g = self.g;
        if g.tok(q + 1) == k::PATH && g.tok(q + 2).kind() == k::LT {
            // `Self::<u8>(1)`: this name has its arguments.
            CompileError::new(q + 3, "type arguments are not allowed on self constructor")
                .with_code(109)
                .label("type argument not allowed")
                .beside(q, crate::marks::Extent::Token, "not allowed on self constructor")
                .raise();
        }
        let is_called = g.tok(q + 1).kind() == k::LP;
        let end = if is_called { g.behind_tree(q + 1) } else { q + 1 };
        let msg = "the `Self` constructor can only be used with tuple or unit structs";
        let e = CompileError::new(q, msg).unlabelled().marking(crate::marks::Extent::UpTo(end));
        let is_struct = self.adt_of(self.self_ty).is_some_and(|a| !g.adts[a].is_enum());
        if !is_struct || q >= crate::X0 {
            e.raise();
        }
        let edit = crate::fail::Edit { from: q, to: end, is_behind: false, with: "Self { /* fields */ }".into() };
        e.remark(crate::fail::Remark {
            level: "help",
            text: "use curly brackets".into(),
            ways: vec![vec![edit]],
            applicability: crate::fail::Applicability::HasPlaceholders,
            ..crate::fail::Remark::default()
        })
        .raise()
    }
    /// The module that block `m` is in, or itself.
    fn outer_module(&self, mut m: u32) -> u32 {
        while self.g.modules[m as usize].block {
            m = self.g.modules[m as usize].parent;
        }
        m
    }
    fn step_into(&self, parent: Def, name: u32) -> Def {
        let g = self.g;
        match dk(parent) {
            d::MOD if name == s::SUPER => mkdef(d::MOD, g.modules[di(parent)].parent),
            d::MOD => g.lookup(di(parent) as u32, name, 0),
            _ => Def::NONE,
        }
    }
    /// `name` at `q`, the first of a path, is in no scope. `what`: the kind of thing needed, if it is the only one.
    fn nowhere(&self, q: u32, name: &str, what: Option<&str>) -> ! {
        let Some(what) = what else {
            let kind = if name.starts_with(char::is_uppercase) {
                "type"
            } else {
                "module or crate"
            };
            CompileError::new(q, format!("cannot find {kind} `{name}` in this scope"))
                .with_code(433)
                .raise()
        };
        let outside = self.outside(q);
        let (text, code) = match outside {
            Some((Outside::Parameter, true)) => ("can't use generic parameters from outer item", 401),
            Some((Outside::Parameter, false)) => ("generic parameters may not be used in const operations", 0),
            Some((Outside::Variable, false)) => ("attempt to use a non-constant value in a constant", 435),
            Some((Outside::Variable, true)) => ("can't capture dynamic environment in a fn item", 434),
            None if self.g.tok(q) == kw(s::SELFTY)
                && matches!(code_of(what, true), 423 | 531)
                && self.self_ty != Ty::NONE =>
            {
                self.no_constructor_of_self(q)
            }
            None if what == "type" && q < crate::X0 && pattern_for_type(self.g, q).is_some() => {
                pattern_for_type(self.g, q).expect("it is one").raise()
            }
            None => {
                let msg = format!("cannot find {what} `{name}` in this scope");
                let of_types = self.first_of_path(q);
                let of_types =
                    if dk(of_types) == d::MOD && of_types != self.scoped(self.module, self.g.tok(q).payload(), 0) {
                        // A crate that nothing has brought into scope.
                        Def::NONE
                    } else {
                        of_types
                    };
                let is_called = self.g.tok(q + 1).kind() == k::LP && q < crate::X0;
                if of_types.is_none() && is_called && crate::similar_macros::is_macro(self.g, q, name) {
                    let e = CompileError::new(q, msg).with_code(423);
                    let way = vec![crate::fail::Edit::behind(q, "!")];
                    e.note(format!("a macro named `{name}` exists in another namespace"))
                        .remark(crate::fail::Remark {
                            level: "help",
                            text: "use `!` to invoke the macro".into(),
                            ways: vec![way],
                            applicability: crate::fail::Applicability::MaybeIncorrect,
                            ..crate::fail::Remark::default()
                        })
                        .raise()
                }
                let mut code = code_of(what, of_types.is_some());
                // Something else has that name.
                let is_there = || {
                    let sym = self.g.tok(q).payload();
                    self.scoped(self.module, sym, 1).is_some() || crate::forms::BUILTIN.contains(&name)
                };
                if what == "type" && is_there() {
                    code = 573;
                }
                let e = CompileError::new(q, msg).with_code(code);
                if code == 423 {
                    self.among_types(e, of_types, q, q + 1).raise()
                }
                e.raise()
            }
        };
        CompileError::new(q, text).with_code(code).raise()
    }
    /// `name` at `q` is not in `parent`, which the path before it leads to.
    fn no_member_of(&mut self, parent: Def, q: u32, name: &str, what: &str) -> ! {
        let g = self.g;
        let owner = match dk(parent) {
            d::MOD => {
                let m = di(parent);
                let hidden = (0..2)
                    .map(|ns| g.lookup_vis(m as u32, g.tok(q).payload(), ns, self.module))
                    .find(|x| x.0.is_some() && !g.is_visible(x.1, self.module))
                    .map(|x| x.0);
                if let Some(hidden) = hidden {
                    crate::wording::private(g, m as u32, g.tok(q).payload(), hidden, q).raise();
                }
                let path = self.path_text(self.path_begin(q), q - 1);
                let place = match g.modules[m].parent {
                    0 if path == "crate" => "the crate root".to_string(),
                    0 => format!("crate `{path}`"),
                    _ => format!("module `{path}`"),
                };
                let of_types = g.lookup(m as u32, g.tok(q).payload(), 0);
                let code = code_of(what, of_types.is_some());
                let e = CompileError::new(q, format!("cannot find {what} `{name}` in {place}")).with_code(code);
                if code == 423 {
                    self.among_types(e, of_types, self.path_begin(q), q + 1).raise()
                }
                e.raise()
            }
            d::TRAIT => {
                let of = g.name(g.traits[TraitId::at(di(parent) as u32)].name);
                let start = self.path_begin(q);
                if g.tok(start) != k::LT {
                    self.trait_as_type(TraitId::at(di(parent) as u32), start, what);
                }
                let what = if what == "type" {
                    "associated type"
                } else {
                    "method or associated constant"
                };
                CompileError::new(q, format!("cannot find {what} `{name}` in trait `{of}`"))
                    .with_code(576)
                    .raise()
            }
            d::TYPE => parent,
            _ => fail(q, format!("cannot find {what} `{name}` in this scope")),
        };
        if what == "type" {
            let of = self.adt_of(owner.ty()).map(|a| &g.adts[a]);
            let variants = of.into_iter().flat_map(|of| of.variants..of.variants + of.nvariants);
            if let Some(variant) = { variants }.find(|v| g.name(g.variants[*v as usize].name) == name) {
                self.found_no_type(mkdef(d::VARIANT, variant), self.path_begin(q), q);
            }
            if of.is_some_and(|of| of.is_enum()) {
                let ty = owner.ty();
                let text = format!("no variant named `{name}` found for enum `{}`", self.open_name(ty));
                self.with_similar_variant(ty, q, true, CompileError::new(q, text).with_code(599))
                    .raise()
            }
        }
        if what == "type" {
            CompileError::new(self.path_begin(q), "ambiguous associated type")
                .with_code(223)
                .raise();
        }
        let ty = owner.ty();
        if g.tok(q - 1) == k::PATH && g.tok(q - 2) == kw(s::SELFTY) {
            let ty = self.self_ty;
            self.none_in_type(ty, self.tn(ty), q, what);
        }
        self.none_in_type(ty, self.open_name(ty), q, what)
    }
    /// The type `ty`, called `of`, has nothing with the name at `q`.
    fn none_in_type(&mut self, ty: Ty, of: String, q: u32, what: &str) -> ! {
        let g = self.g;
        let ty = self.sh(ty);
        let kind = self.kind_in_message(ty);
        let symbol = g.tok(q).payload();
        let (name, shown) = (g.name(symbol), self.unapplied(ty, symbol).unwrap_or(of.clone()));
        let in_pattern = what.ends_with("type") || what.ends_with("constant");
        let is_enum = kind == "enum";
        let sort = if is_enum {
            "variant, associated function, or constant"
        } else {
            "associated function or constant"
        };
        let error = if is_enum && g.tok(q + 1).kind() == k::LC && in_pattern {
            CompileError::new(q, format!("no variant named `{name}` found for enum `{shown}`"))
        } else {
            let text = format!("no {sort} named `{name}` found for {kind} `{shown}` in the current scope");
            CompileError::new(q, text).label(format!("{sort} not found in `{of}`"))
        };
        let error = error.with_code(599);
        let is_arm = g.tok(q + 1).kind() == k::LC && {
            let behind = g.tok(q + 2 + g.tok(q + 1).payload());
            matches!(behind, k::FATARROW | k::EQ | k::OR) || behind == kw(s::IF)
        };
        let in_pattern = is_arm || what.contains("pattern") || what.contains("tuple variant");
        let error = self.with_similar_variant(ty, q, in_pattern, error);
        self.with_similar_item(ty, q, error).raise()
    }
    /// The name of a type without arguments, as `Vec<_>`.
    fn open_name(&self, ty: Ty) -> String {
        let g = self.g;
        let Some(a) = self.adt_of(ty) else { return self.tn(ty) };
        let adt = &g.adts[a];
        g.name_of_adt(a, &vec!["_".to_string(); adt.np as usize])
    }
    /// Fails: the path from `start` goes through a trait as if that were a type.
    fn trait_as_type(&self, tr: TraitId, start: u32, what: &str) {
        let g = self.g;
        if what == "type" {
            CompileError::new(start, "ambiguous associated type").with_code(223).raise();
        }
        if g.edition(start) >= "2021" {
            CompileError::new(start, "expected a type, found a trait")
                .with_code(782)
                .raise();
        }
        if g.no_dyn(tr.into()).is_some() {
            let msg = format!("the trait `{}` is not dyn compatible", g.name(g.traits[tr].name));
            CompileError::new(start, msg).with_code(38).raise();
        }
    }
    fn path_begin(&self, q: u32) -> u32 {
        crate::spans::path_start(self.g, q)
    }
    /// Is the name at `q` one of a body or item around the one that it is in? With true if there is an item between.
    fn outside(&self, q: u32) -> Option<(Outside, bool)> {
        let g = self.g;
        let name = g.tok(q);
        // `sibling`: `p` is in what stands before the item or statement around, not in its head.
        let (mut p, mut sibling, mut crossed, mut left_block) = (q, false, false, false);
        let items = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::IMPL, s::STATIC, s::TYPE, s::MOD];
        while p > 2 {
            p -= 1;
            let word = g.tok(p);
            match word.kind() {
                k::EOF => return None,
                k::SEMI => sibling = true,
                k::LC => (sibling, left_block) = (false, true),
                k::RP if !sibling && self.is_params(crate::attr::open_of(g, p)) => {
                    let open = crate::attr::open_of(g, p);
                    if (open..p).any(|q| g.tok(q) == name && g.tok(q + 1) == k::COLON) {
                        return Some((Outside::Variable, crossed));
                    }
                    p = open;
                }
                k::RC => {
                    p = crate::attr::open_of(g, p);
                    sibling = true;
                }
                k::RP | k::RB | k::NTC => p = crate::attr::open_of(g, p),
                // Not the `let` whose value this is.
                k::KW if word == kw(s::LET) && (sibling || left_block) => {
                    let end = (p..q).find(|q| matches!(g.tok(*q), k::EQ | k::COLON | k::SEMI)).unwrap_or(p);
                    if (p..end).any(|q| g.tok(q) == name) {
                        return Some((Outside::Variable, crossed));
                    }
                }
                k::KW if !sibling => crossed |= items.iter().any(|item| word == kw(*item)),
                k::IDENT if !sibling && word == name && self.is_parameter(p) => {
                    return Some((Outside::Parameter, crossed));
                }
                _ => {}
            }
        }
        None
    }
    /// Is this the `(` of the parameters of a fn?
    fn is_params(&self, open: u32) -> bool {
        let before = crate::spans::generics_of(self.g, open);
        before > 2 && self.g.tok(before - 2) == kw(s::FN)
    }
    /// Is the name at `p` declared there in a list of generic parameters?
    fn is_parameter(&self, p: u32) -> bool {
        let g = self.g;
        if !matches!(g.tok(p - 1), k::LT | k::COMMA) && g.tok(p - 1) != kw(s::CONST) {
            return false;
        }
        let mut q = p - 1;
        while !matches!(g.tok(q).kind(), k::LC | k::RC | k::SEMI | k::LP | k::EOF) && q > 2 {
            if g.tok(q) == k::LT {
                let heads = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::TYPE];
                return g.tok(q - 1) == kw(s::IMPL) || heads.iter().any(|head| g.tok(q - 2) == kw(*head));
            }
            q -= 1;
        }
        false
    }
    /// Fails: nothing tells a type that is open at `q`. rustc names the variable that has it, or the trait whose fn is
    /// called without one.
    #[cold]
    pub(super) fn nothing_tells(&self, q: u32) -> ! {
        let g = self.g;
        if g.tok(q).kind() == k::RP && g.tok(crate::attr::open_of(g, q) - 1).kind() == k::IDENT {
            let name = crate::attr::open_of(g, q) - 1;
            let start = crate::spans::path_start(g, name);
            let mut owner = if start < name {
                self.first_of_path(start)
            } else {
                Def::NONE
            };
            for p in (start + 2..name).step_by(2) {
                owner = self.step_into(owner, g.tok(p).payload());
            }
            if dk(owner) == d::TRAIT {
                let msg = "cannot call associated function on trait without specifying the corresponding `impl` type";
                CompileError::new(start, msg).with_code(790).raise();
            }
        }
        fail(crate::spans::untyped_let(g, q).unwrap_or(q), "type annotations needed")
    }
    /// Fails: the label at `q` belongs to no loop or block around it, or to one outside of the closure it is in.
    #[cold]
    pub(super) fn no_label(&self, q: u32) -> ! {
        let g = self.g;
        let name = g.name(g.tok(q).payload());
        let mut p = if q < crate::X0 { q } else { 0 }; // A macro does not see the labels around it.
        while !matches!(g.tok(p).kind(), k::EOF) && g.tok(p) != kw(s::FN) && p > 2 {
            p -= 1;
            if g.tok(p) == g.tok(q) && g.tok(p + 1) == k::COLON {
                CompileError::new(q, format!("use of unreachable label `'{name}`"))
                    .with_code(767)
                    .raise();
            }
            if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC | k::NTC) {
                p = crate::attr::open_of(g, p);
            }
        }
        fail(q, format!("use of undeclared label `'{name}`"))
    }
    /// Fails: `given` has no field `name`, which is at the cursor, nor has the type `ty` that it leads to.
    #[cold]
    pub(super) fn no_such_part(&mut self, given: E, ty: Ty, name: u32, is_number: bool) -> ! {
        let g = self.g;
        let shown = self.tn(self.sh(given.ty()));
        if !is_number {
            self.no_plain_field(ty);
            self.no_method_as_field(given, &shown);
        }
        let name = if is_number {
            name.to_string()
        } else {
            g.name(name).to_string()
        };
        let error = CompileError::new(self.p, format!("no field `{name}` on type `{shown}`"));
        self.with_similar_field(given, self.p, &name, error).raise()
    }
    /// Fails if type `ty`, which has no such field, never has fields.
    #[cold]
    pub(super) fn no_plain_field(&self, ty: Ty) {
        let ty = self.sh(ty);
        let at = self.p;
        if (is_int(ty) || self.is_flo(ty) || matches!(ty, t::BOOL | t::CHAR)) || matches!(self.lk_any(ty), Lt::IntVar) {
            let msg = format!("`{}` is a primitive type and therefore doesn't have fields", self.tn(ty));
            CompileError::new(at, msg).with_code(610).raise();
        }
    }
    /// Fails: the struct or variant `ty` is made at `start` without some of its `n` fields from `fields` on.
    #[cold]
    pub(super) fn not_filled(&self, start: u32, ty: Ty, fields: u32, n: u32, given: &dyn Fn(u32) -> bool) -> ! {
        let hidden = |i: u32| !given(i) && !self.g.sees(self.g.fields[(fields + i) as usize].vis, self.module);
        if (0..n).any(hidden) {
            let msg = format!("cannot construct `{}` with struct literal syntax due to private fields", self.tn(ty));
            fail(start, msg);
        }
        let missing: Vec<String> = self.names_of(fields, n, given);
        let list = match &missing[..] {
            [one] => format!("field {one}"),
            [first, second] => format!("fields {first} and {second}"),
            [first, second, third] => format!("fields {first}, {second} and {third}"),
            [first, second, third, more @ ..] => {
                let plural = if more.len() == 1 { "" } else { "s" };
                format!("fields {first}, {second}, {third} and {} other field{plural}", more.len())
            }
            [] => "fields".into(),
        };
        let msg = format!("missing {list} in initializer of `{}`", self.tn(ty));
        CompileError::new(start, msg).with_code(63).raise()
    }
    /// The names of those of the `n` fields from `fields` on that are not `given`.
    pub(super) fn names_of(&self, fields: u32, n: u32, given: &dyn Fn(u32) -> bool) -> Vec<String> {
        let name = |i: u32| self.g.name(self.g.fields[(fields + i) as usize].name);
        (0..n).filter(|i| !given(*i)).map(|i| format!("`{}`", name(i))).collect()
    }
}

/// The error if `q`, where no type is found, is in the pattern of a parameter of `fn(..)` or `Fn(..)`, which only have
/// types.
#[cold]
fn pattern_for_type(g: &G, q: u32) -> Option<CompileError> {
    let mut open = crate::around::opener(g, q);
    // Of `(a, b): (u8, u8)` it is what is around the first bracket.
    let is_list =
        |open: u32| g.tok(open).kind() == k::LP && (g.tok(open - 1) == kw(s::FN) || g.tok(open - 1).kind() == k::IDENT);
    if !is_list(open) && matches!(g.tok(open).kind(), k::LP | k::LB) {
        open = crate::around::opener(g, open);
    }
    if open < 3 || !is_list(open) {
        return None;
    }
    let close = open + g.tok(open).payload();
    let mut start = open + 1;
    let mut colon = None;
    let mut at = open + 1;
    while at < close {
        match g.tok(at) {
            k::COMMA if at > q => break,
            k::COMMA => (start, colon) = (at + 1, None),
            k::COLON => colon = colon.or(Some(at)),
            _ => {}
        }
        at = g.behind_tree(at);
    }
    let colon = colon.filter(|colon| q < *colon)?;
    let of = if g.tok(open - 1) == kw(s::FN) {
        "function pointer types"
    } else {
        "parenthesized argument lists"
    };
    // A name with something before it is read as a parameter, anything else as a mistake.
    let has_name = colon == start + 2 && matches!(g.tok(start), k::AND) || g.tok(start) == kw(s::MUT);
    let e = CompileError::new(start, format!("patterns aren't allowed in {of}"));
    Some(
        e.with_code(if has_name { 561 } else { 642 })
            .marking(crate::marks::Extent::UpTo(colon)),
    )
}
