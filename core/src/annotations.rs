//! What rustc says where nothing tells a type: which variable or type parameter it is of, and how to give it.
use super::*;
use crate::fail::{Applicability, Edit, Remark};
use crate::marks::Extent;

const KNOWN: &str = "type must be known at this point";
const TYPE: &str = "/* Type */";

/// A type parameter that a call or a value left open.
#[derive(Clone, Copy)]
pub struct Origin {
    /// The variable that stands for it.
    pub var: Ty,
    /// The fn, struct or enum, and which of its parameters it is.
    pub owner: Def,
    pub param: u32,
    /// The `(` of the call, or the last token of the path.
    pub tok: u32,
}

/// Where the call or value of an origin is written, all in the source.
struct Spot {
    /// The last name of the path, and where the path begins.
    name: u32,
    start: u32,
    /// Behind the arguments, if there are any.
    end: u32,
    is_method: bool,
    is_generic: bool,
}

impl Fx<'_> {
    /// The parameters of fn `f`, called with the variables from `gv` on at the `(` where the cursor is.
    #[cold]
    pub(super) fn note_origins(&mut self, f: FnId, gv: u32) {
        let g = self.g;
        let fun = &g.fns[f];
        // Of a fn that was found for a type that is known there are no variables.
        if gv as usize + fun.np as usize > self.ltl.len() {
            return;
        }
        for i in 0..fun.np as u32 {
            let var = self.ltl[(gv + i) as usize];
            // A parameter of the impl is one of the type that it is of.
            let of_type = g
                .adt(fun.self_ty)
                .filter(|_| fun.home.is_own() && fun.self_ty != Ty::NONE)
                .and_then(|a| {
                    let Some(Tk::App(adt, from)) = g.itself(fun.self_ty) else {
                        return None;
                    };
                    let at = g.list(from).iter().position(|t| *t == Ty::param(i))?;
                    let _ = a;
                    Some((adt.def(), at as u32))
                });
            let (owner, param) = of_type.unwrap_or((mkdef(d::FN, f.bits()), i));
            self.room.origins.push(Origin { var, owner, param, tok: self.room.p });
        }
    }
    /// The same for a struct or variant of type `adt`, whose name is before the cursor.
    #[cold]
    pub(super) fn note_origins_of_type(&mut self, adt: AdtId, from: u32, n: u32) {
        for i in 0..n {
            let var = self.ltl[(from + i) as usize];
            self.room
                .origins
                .push(Origin { var, owner: adt.def(), param: i, tok: self.room.p - 1 });
        }
    }

    fn is_unsolved(&self, ty: Ty) -> bool {
        let ty = self.sh(ty);
        ty.is_local() && self.is_var(ty) && matches!(self.lk(ty), Lt::Var)
    }
    /// The first variable in `ty` that nothing has told.
    fn unsolved_in(&self, ty: Ty) -> Option<Ty> {
        let ty = self.sh(ty);
        if !ty.is_local() {
            return None;
        }
        if mods(ty) != 0 {
            return self.unsolved_in(self.der(ty).1);
        }
        match self.lk(ty) {
            Lt::Var => Some(ty),
            Lt::App(_, from) | Lt::Tuple(from) => self.telems(from).find_map(|x| self.unsolved_in(x)),
            Lt::Array(el, _) | Lt::Slice(el) => self.unsolved_in(el),
            _ => None,
        }
    }
    fn origin_of(&self, var: Ty) -> Option<Origin> {
        // Several may be the same variable by now: that says most whose parameter has a bound.
        let mut same = self.origins.iter().filter(|x| self.sh(x.var) == var);
        same.clone()
            .find(|x| self.bound_of(x).is_some())
            .or_else(|| same.next())
            .copied()
    }
    /// The name of the parameter that an unsolved variable stands for. None for one in the text of a macro.
    fn param_name(&self, var: Ty) -> Option<String> {
        let g = self.g;
        let origin = self
            .origin_of(var)
            .filter(|x| x.tok < crate::X0 && !self.spot(x.tok).is_generic)?;
        let names = self.parameters_of(origin.owner);
        names.get(origin.param as usize).filter(|_| g.tok(origin.tok) != 0).cloned()
    }
    /// The type parameters of a fn with those of its impl, or of a type.
    fn parameters_of(&self, owner: Def) -> Vec<String> {
        let g = self.g;
        let list = |gt: u32| {
            let names = if gt & !GC == 0 {
                vec![]
            } else {
                crate::wording::param_names(g, gt)
            };
            names.into_iter().filter(|name| !name.starts_with('\''))
        };
        if dk(owner) == d::FN {
            let f = &g.fns[FnId::of(owner)];
            let own: Vec<String> = list(f.gt).collect();
            // Those before are of the impl or the trait.
            let outer = (f.np as usize).saturating_sub(own.len());
            (0..outer).map(|_| "Self".to_string()).chain(own).collect()
        } else {
            // Those with a default need not be given.
            let gt = g.adts[AdtId::of(owner)].gt;
            list(gt).take(crate::wording::takes(g, gt).0 as usize).collect()
        }
    }

    /// `ty` as a type to be written: what is known is `_`, what is not has the name of its parameter.
    fn to_write(&self, ty: Ty) -> String {
        let ty = self.sh(ty);
        if self.unsolved_in(ty).is_none() && mods(ty) == 0 {
            return "_".into();
        }
        if mods(ty) != 0 {
            let (kind, inner) = self.der(ty);
            let sign = match kind {
                REF => "&",
                MUTREF => "&mut ",
                CPTR => "*const ",
                _ => "*mut ",
            };
            return format!("{sign}{}", self.to_write(inner));
        }
        let list = |l: Elems| self.telems(l).map(|x| self.to_write(x)).collect::<Vec<_>>();
        match self.lk(ty) {
            Lt::Var => self.param_name(ty).unwrap_or("_".into()),
            Lt::App(_, from) => {
                let whole = self.tn(ty);
                let name = whole.split('<').next().unwrap_or("").to_string();
                // Those that are as by default are not written.
                let mut depth = 0;
                let commas = whole.chars().filter(|c| {
                    depth +=
                        (*c == '<' || *c == '(' || *c == '[') as i32 - (*c == '>' || *c == ')' || *c == ']') as i32;
                    *c == ',' && depth == 1
                });
                let count = (commas.count() as u32 + 1).min(from.len());
                format!("{name}<{}>", list(from)[..count as usize].join(", "))
            }
            Lt::Tuple(from) => format!("({}{})", list(from).join(", "), if from.len() == 1 { "," } else { "" }),
            Lt::Array(el, _) => {
                let whole = self.tn(ty);
                let len = whole.rsplit("; ").next().unwrap_or("_]").to_string();
                format!("[{}; {len}", self.to_write(el))
            }
            Lt::Slice(el) => format!("[{}]", self.to_write(el)),
            _ => "_".into(),
        }
    }

    fn spot(&self, tok: u32) -> Spot {
        let g = self.g;
        let is_call = g.tok(tok).kind() == k::LP;
        let mut last = tok - is_call as u32;
        let is_generic = matches!(g.tok(last), k::GT | k::SHR);
        if is_generic {
            last = crate::spans::open_angle(g, last) - 2;
        }
        let is_method = g.tok(last - 1) == k::DOT;
        let start = if is_method {
            last
        } else {
            crate::spans::path_start(g, last)
        };
        let open = if is_call { tok } else { tok + 1 };
        let end = if g.tok(open).kind() == k::LP {
            open + g.tok(open).payload() + 1
        } else {
            tok + 1
        };
        Spot { name: last, start, end, is_method, is_generic }
    }

    /// `|x| x * 2`: the parameter of a closure of which an operator needs to know the type.
    fn of_operator(&self, e: &CompileError) -> Option<CompileError> {
        let g = self.g;
        if e.tok >= crate::X0 {
            return None;
        }
        let of_name = |q: u32| {
            self.let_types
                .iter()
                .rev()
                .find(|x| g.tok(x.0) == g.tok(q))
                .map(|x| self.sh(x.1))
        };
        // Which one has no type, where the operator is, how far that is marked, and what it needs.
        let (var, sign, extent, code, notes) = match g.tok(e.tok - 1) {
            kw_as if kw_as == kw(s::AS) => (of_name(e.tok - 2)?, e.tok - 2, Extent::Token, 282, vec![]),
            k::MINUS | k::BANG if !crate::spans::ends_operand(g.tok(e.tok - 2)) => {
                let sign = e.tok - 1;
                let operand = of_name(e.tok)?;
                let name = if g.tok(sign) == k::MINUS { "Neg" } else { "Not" };
                let notes = vec![
                    format!("cannot satisfy `<_ as {name}>::Output == _`"),
                    format!("the type must also implement `{name}`"),
                ];
                (operand, sign, Extent::UpTo(sign + 2), 284, notes)
            }
            _ => {
                let ob = self
                    .pending
                    .iter()
                    .find(|ob| ob.tk == Written::at(e.tok) && ob.tr.as_operator().is_some())?;
                // None is noted for `x += y`.
                let sign = self.binops.iter().rev().find(|x| x.0 == e.tok)?.1;
                let assigns = sign == 0;
                let sign = if assigns {
                    crate::spans::primary_start(g, e.tok + 1) - 1
                } else {
                    sign
                };
                let o = ob.tr.as_operator()?;
                let operands = self.elems(ob.args);
                let right = match self.lk(self.sh(operands[1])) {
                    Lt::IntVar => "i32".to_string(),
                    Lt::FloatVar => "f64".to_string(),
                    _ => self.tn(operands[1]),
                };
                let is_comparison = o.is_comparison();
                let notes = if is_comparison {
                    let name = if matches!(o, op::EQ | op::NE) {
                        "PartialEq"
                    } else {
                        "PartialOrd"
                    };
                    vec![format!("the type must implement `{name}<{right}>`")]
                } else {
                    let names = ["Mul", "Div", "Rem", "Add", "Sub", "Shl", "Shr", "BitAnd", "BitXor", "BitOr"];
                    let name = names.get(o as usize)?;
                    if assigns {
                        vec![format!("the type must implement `{name}Assign<{right}>`")]
                    } else {
                        vec![
                            format!("cannot satisfy `<_ as {name}<{right}>>::Output == _`"),
                            format!("the type must also implement `{name}<{right}>`"),
                        ]
                    }
                };
                (self.sh(operands[0]), sign, Extent::Token, 283 + !(is_comparison || assigns) as u16, notes)
            }
        };
        let is_parameter =
            |at: u32| matches!(g.tok(at - 1), k::OR | k::COMMA) && matches!(g.tok(at + 1), k::OR | k::COMMA);
        let same = self.let_types.iter().find(|x| self.is_unsolved(var) && self.sh(x.1) == var);
        let at = same.map(|x| x.0).filter(|at| *at < crate::X0 && is_parameter(*at))?;
        let mut told = CompileError::new(at, "type annotations needed")
            .with_code(code)
            .beside(sign, extent, KNOWN);
        for text in notes {
            told = told.remark(Remark { level: "note", text, ..Remark::default() });
        }
        Some(told.remark(Remark {
            level: "help",
            text: "consider giving this closure parameter an explicit type".into(),
            ways: vec![vec![Edit::behind(at, format!(": {TYPE}"))]],
            applicability: Applicability::HasPlaceholders,
            ..Remark::default()
        }))
    }

    /// `e`, which says only that a type is not known, in the words of rustc.
    #[cold]
    pub fn annotate(&self, e: CompileError) -> CompileError {
        let g = self.g;
        if let Some(told) = self.of_operator(&e) {
            return told;
        }
        let mut asked = self.pending.iter().find(|ob| ob.tk == Written::at(e.tok)).copied();
        let of_bound = asked.and_then(|ob| {
            let args = self.norm(ob.args, false);
            // Not each question is one about a trait.
            let me = (ob.tr.is_trait()).then(|| self.trself(ob.tr.expect_trait(), args));
            me.and_then(|me| self.unsolved_in(me)).or_else(|| self.unsolved_in(args))
        });
        let is_open = |x: &&Origin| self.is_unsolved(x.var) && self.in_source(x).is_some();
        let mut open: Vec<Origin> = self.origins.iter().filter(is_open).copied().collect();
        // First what a trait could tell, as the result of `parse`.
        open.sort_by_key(|x| (self.bound_of(x).is_none(), x.tok));
        // `x.f()`, where the type of `x` has to be known before all is read.
        let receiver = (e.tok < crate::X0 && g.tok(e.tok.max(1) - 1) == k::DOT)
            .then(|| self.declared(e.tok - 2))
            .flatten()
            .and_then(|at| self.let_types.iter().rev().find(|x| x.0 == at))
            .and_then(|(_, ty)| self.unsolved_in(*ty));
        let is_loop = e.tok != 0 && g.tok(e.tok - 1) == kw(s::FOR);
        if !self.is_at_end() && receiver.is_none() && !is_loop && !self.is_of_closure(e.tok) {
            // `None.unwrap()`, or the result of something like `parse`.
            let is_direct = |x: &&Origin| self.is_unsolved(x.var) && self.spot(x.tok).end + 1 == e.tok;
            let has_bound = |x: &&Origin| self.is_unsolved(x.var) && self.bound_of(x).is_some();
            let mut in_text = self.origins.iter().filter(|x| x.tok < crate::X0);
            if e.tok < crate::X0 && !in_text.any(|x| is_direct(&x) || has_bound(&x)) {
                return if e.more.is_some() {
                    e
                } else {
                    e.label("cannot infer type")
                };
            }
        }
        let var = match of_bound.or(receiver) {
            Some(var) => var,
            None => match open.first() {
                Some(first) => self.sh(first.var),
                None => match self.let_types.iter().find_map(|(_, ty)| self.unsolved_in(*ty)) {
                    Some(var) if !self.is_of_closure(e.tok) => var,
                    _ => return self.of_variable(e),
                },
            },
        };
        let asks_for = |ob: &&Ob| {
            let args = self.norm(ob.args, false);
            let mut found = false;
            self.each_unsolved(args, &mut |x| found |= x == var);
            found && ob.tr.is_trait()
        };
        asked = asked.or_else(|| self.pending.iter().find(asks_for).copied());
        let origin = self.origin_of(var);
        let is_early = !self.is_at_end();
        if let Some(e) = origin.filter(|_| !is_early).and_then(|origin| self.of_trait_alone(&origin)) {
            return e;
        }
        // An argument of a macro is no part of the value of a `let`, as rustc sees it.
        let of_macro = origin.is_some_and(|x| x.tok >= crate::X0 && self.in_source(&x).is_some());
        let origin = origin.and_then(|x| Some(Origin { tok: self.in_source(&x)?, ..x }));
        let holds = |ty: Ty| {
            let mut found = false;
            self.each_unsolved(ty, &mut |x| found |= x == var);
            found
        };
        // The variable of a `let` whose value has it.
        let declared = self.let_types.iter().filter(|_| !of_macro).find(|(at, ty)| {
            let begins = g.tok(at - 1) == kw(s::LET) || g.tok(at - 1) == kw(s::MUT) && g.tok(at - 2) == kw(s::LET);
            begins && matches!(g.tok(at + 1), k::EQ | k::SEMI) && holds(*ty)
        });
        // The bound of the parameter itself, if no question about it is left.
        let of_param = origin.and_then(|x| self.bound_of(&x));
        let is_given = origin.is_some_and(|x| self.spot(x.tok).is_generic);
        // What else asks for a trait of that type, as a macro that prints it, is not said.
        let of_trait = origin.is_some_and(|x| dk(x.owner) == d::FN && g.fns[FnId::of(x.owner)].of_trait().is_some());
        let asked_for = asked.and_then(|ob| ob.tr.as_trait()).filter(|tr| self.tells_types(*tr));
        let tr = asked_for.filter(|tr| of_trait || of_param == Some(*tr)).or(of_param);
        let mut notes: Vec<Remark> = vec![];
        let mut code = 282;
        if let Some(tr) = tr {
            let name = g.name(g.traits[tr].name);
            let note = |text: String| Remark { level: "note", text, ..Remark::default() };
            if name == "FromStr" {
                code = 284;
                notes.push(note("cannot satisfy `<_ as FromStr>::Err == _`".into()));
                if !is_given {
                    notes.push(note("the type must also implement `FromStr`".into()));
                }
            } else if name != "Sized" {
                code = 283;
                let args = asked.map_or(String::new(), |ob| self.trargs_text(tr, self.norm(ob.args, false)));
                notes.push(note(format!("the type must implement `{name}{args}`")));
                if let Some(origin) = origin {
                    notes.extend(crate::requires::bound_of(g, self.spot(origin.tok).name, tr));
                    let f = (dk(origin.owner) == d::FN).then(|| g.name(g.fns[FnId::of(origin.owner)].name));
                    if name == "From" && f == Some("into") {
                        let me = args.trim_start_matches('<').trim_end_matches('>').to_string();
                        notes.push(note(format!("required for `{me}` to implement `Into<_>`")));
                    }
                }
            }
        }
        let help = |text: String, way: Vec<Edit>| Remark {
            level: "help",
            text,
            ways: vec![way],
            applicability: Applicability::HasPlaceholders,
            ..Remark::default()
        };
        let mut e = if let Some(&(at, ty)) = declared {
            let ty = self.sh(ty);
            let variable = g.name(g.tok(at).payload());
            let is_bare = self.is_unsolved(ty);
            let start = at - (g.tok(at - 1) == kw(s::MUT)) as u32;
            let msg = if is_bare {
                "type annotations needed".to_string()
            } else {
                format!("type annotations needed for `{}`", self.tn(ty))
            };
            let mut e = CompileError::new(start, msg).marking(Extent::UpTo(at + 1));
            if let Some(origin) = origin {
                let spot = self.spot(origin.tok);
                e = if spot.is_method {
                    e.beside(spot.name, Extent::Token, KNOWN)
                } else {
                    e.beside(spot.start, Extent::UpTo(spot.end), KNOWN)
                };
            } else if g.tok(at + 1) == k::EQ {
                e = e.beside(at + 2, Extent::Expr, KNOWN);
            }
            let is_collected = origin.is_some_and(|x| {
                dk(x.owner) == d::FN
                    && g.name(g.fns[FnId::of(x.owner)].name) == "collect"
                    && g.in_lib(g.fns[FnId::of(x.owner)].module)
            });
            let (written, what) = if is_bare {
                (if is_collected { "Vec<_>" } else { TYPE }.to_string(), String::new())
            } else {
                let written = self.to_write(ty);
                let what = match self.param_name(var) {
                    Some(name) => format!(", where the type for type parameter `{name}` is specified"),
                    None if written.matches('_').count() > 1 => ", where the placeholders `_` are specified".into(),
                    None => ", where the placeholder `_` is specified".into(),
                };
                (written, what)
            };
            let way = vec![Edit::behind(at, format!(": {written}"))];
            notes.push(help(format!("consider giving `{variable}` an explicit type{what}"), way));
            e
        } else if let Some(origin) = origin {
            let spot = self.spot(origin.tok);
            let names = self.parameters_of(origin.owner);
            let Some(name) = names.get(origin.param as usize).filter(|name| *name != "Self") else {
                return e;
            };
            let (kind, owner) = self.described(origin.owner, spot.is_method);
            let constant = self.const_param(origin.owner, name);
            let what = if constant.is_some() {
                "the value of the const"
            } else {
                "type of the type"
            };
            let label = format!("cannot infer {what} parameter `{name}` declared on the {kind} `{owner}`");
            if let Some(at) = constant {
                code = 284;
                if g.mine(at) {
                    let place = crate::fail::Labelled {
                        tok: at,
                        extent: Extent::UpTo(g.skip_ty(at + 3)),
                        label: format!("required by this const generic parameter in `{owner}`"),
                    };
                    notes.insert(
                        0,
                        Remark {
                            level: "note",
                            text: format!("required by a const generic parameter in `{owner}`"),
                            places: vec![place],
                            ..Remark::default()
                        },
                    );
                }
            }
            if !spot.is_generic {
                // The type stands before the name of its fn, but a variant has the arguments itself.
                let is_fn_of_type =
                    dk(origin.owner) != d::FN && g.tok(spot.name).payload() != g.adts[AdtId::of(origin.owner)].name;
                let is_variant = is_fn_of_type && !self.is_fn_name(spot.name);
                let at = if is_fn_of_type && !is_variant {
                    spot.name - 2
                } else {
                    spot.name
                };
                let first = names.iter().take_while(|name| *name == "Self").count();
                // Of several the known ones are written as they are, and the others by their names.
                let given = |i: usize| {
                    let is_same = |x: &&Origin| x.param as usize == i && x.owner == origin.owner;
                    let same = self
                        .origins
                        .iter()
                        .filter(|x| self.in_source(x) == Some(origin.tok))
                        .find(is_same);
                    let ty = same.map(|x| x.var).filter(|ty| self.unsolved_in(*ty).is_none());
                    ty.map_or(names[i].clone(), |ty| self.tn(ty))
                };
                let (args, text) = if names.len() > first + 1 {
                    let all: Vec<String> = (first..names.len()).map(given).collect();
                    (all.join(", "), "consider specifying the generic arguments".to_string())
                } else if constant.is_some() {
                    (format!("/* {name} */"), format!("consider specifying a const for the const parameter `{name}`"))
                } else {
                    (TYPE.to_string(), format!("consider specifying a concrete type for the type parameter `{name}`"))
                };
                notes.push(help(text, vec![Edit::behind(at, format!("::<{args}>"))]));
            }
            CompileError::new(spot.start, "type annotations needed")
                .marking(Extent::UpTo(spot.name + 1))
                .label(label)
        } else {
            return self.of_variable(e);
        };
        for note in notes {
            e = e.remark(note);
        }
        e.with_code(code)
    }

    /// `e`, that a type is not known, where a trait is asked for that several impls could give: rustc says that first.
    #[cold]
    pub fn with_open_trait(&mut self, e: CompileError) -> CompileError {
        let g = self.g;
        let is_plain = e.code().is_none_or(|code| code == "E0282");
        if !is_plain || !self.is_at_end() {
            return e;
        }
        let is_open = |ob: &&Ob| {
            // What an expansion asks for comes behind that a type is not known at all.
            let is_made = ob.tk.token().is_none_or(|tok| {
                let of_macro = || crate::invocation::name_of_call(g, crate::invocation::call_around(g, tok)).is_some();
                tok >= crate::X0 || g.tok(tok) == odd::QUEST || of_macro()
            });
            if is_made {
                return false;
            }
            let tr = ob.tr.as_trait().filter(|tr| self.tells_types(*tr));
            tr.is_some() && self.unsolved_in(self.norm(ob.args, false)).is_some()
        };
        let Some(asked) = self.pending.iter().find(is_open).copied() else {
            return e;
        };
        let (tr, args) = (asked.tr.expect_trait(), self.norm(asked.args, false));
        let me = self.trself(tr, args);
        let what =
            format!("{}: {}{}", self.tn(me), g.trimmed_path(mkdef(d::TRAIT, tr.bits())), self.trargs_text(tr, args));
        let fitting = self.impls_that_fit(tr, args);
        // Of an operator what it gives is asked for: `<f64 as Mul<_>>::Output == f64`.
        let operators = ["Add", "Sub", "Mul", "Div", "Rem", "BitAnd", "BitOr", "BitXor", "Shl", "Shr"];
        let is_operator = g.in_lib(g.traits[tr].module) && operators.contains(&g.name(g.traits[tr].name));
        let e = e.with_code(if is_operator { 284 } else { 283 });
        // rustc lists them if there are not too many, and something of the types is known.
        let is_known = g.traits[tr].np > 1 || !self.is_unsolved(me);
        let own: Vec<Labelled> = fitting
            .iter()
            .filter(|im| g.own(im.tok))
            .map(|im| Labelled {
                tok: crate::attr::head_of(g, im.tok),
                extent: Extent::Definition,
                label: String::new(),
            })
            .collect();
        let has_places = own.len() == fitting.len();
        if (2..10).contains(&fitting.len()) && is_known && has_places {
            let text = format!("multiple `impl`s satisfying `{what}` found");
            let primaries = own.len();
            return e.remark(Remark { level: "note", text, places: own, primaries, ..Remark::default() });
        }
        e
    }
    /// The impls of `tr` whose heads could be meant by `args`, in which types may be unknown.
    #[cold]
    fn impls_that_fit(&mut self, tr: TraitId, args: Ty) -> Vec<TImpl> {
        let g = self.g;
        let head = self.head(self.trself(tr, args));
        let mut fitting = vec![];
        for head in std::iter::once(head).chain((head != ANY).then_some(ANY)) {
            let mut impls = g.impls_for(tr, head, || None);
            while let Some((_, im)) = impls.next(g) {
                if !im.neg && self.tried(|fx| fx.told_by_head(&im, args).is_some()) {
                    fitting.push(im);
                }
            }
        }
        fitting.sort_by_key(|im| im.tok);
        fitting
    }
    /// Was all of the body read when nothing told the type?
    fn is_at_end(&self) -> bool {
        let g = self.g;
        let body = self.cur.map_or(0, |f| g.fns[f].body());
        body == 0 || self.p >= body + g.tok(body).payload()
    }
    /// The word `const` of parameter `param`, if that is one of a constant.
    fn const_param(&self, owner: Def, name: &str) -> Option<u32> {
        let g = self.g;
        let gt = if dk(owner) == d::FN {
            g.fns[FnId::of(owner)].gt
        } else {
            g.adts[AdtId::of(owner)].gt
        } & !GC;
        if gt == 0 {
            return None;
        }
        let is_name = |q: &u32| g.tok(q + 1).kind() == k::IDENT && g.name(g.tok(q + 1).payload()) == name;
        (gt..g.skip_angles(gt)).find(|q| g.tok(*q) == kw(s::CONST) && is_name(q))
    }
    /// The token of an origin in the source, if it is written there and not in the text of a macro.
    fn in_source(&self, origin: &Origin) -> Option<u32> {
        let g = self.g;
        let source = g.srcpos(origin.tok);
        (origin.tok < crate::X0 || g.tok(source) == g.tok(origin.tok)).then_some(source)
    }
    /// `Default::default()`: nothing says of which type the fn is.
    fn of_trait_alone(&self, origin: &Origin) -> Option<CompileError> {
        let g = self.g;
        if dk(origin.owner) != d::FN || origin.param != 0 || origin.tok >= crate::X0 {
            return None;
        }
        let spot = self.spot(origin.tok);
        let of = g.fns[FnId::of(origin.owner)].of_trait()?;
        if spot.is_method || spot.start == spot.name || g.tok(spot.name - 2).payload() != g.traits[of].name {
            return None;
        }
        let msg = "cannot call associated function on trait without specifying the corresponding `impl` type";
        let before = Edit {
            from: spot.start,
            to: spot.start,
            is_behind: false,
            with: "</* self type */ as ".into(),
        };
        let e = CompileError::new(spot.start, msg)
            .with_code(790)
            .marking(Extent::UpTo(spot.end))
            .label("cannot call associated function of trait");
        Some(e.remark(Remark {
            level: "help",
            text: "use a fully-qualified path to a specific available implementation".into(),
            ways: vec![vec![before, Edit::behind(spot.name - 2, ">")]],
            applicability: Applicability::MaybeIncorrect,
            ..Remark::default()
        }))
    }
    /// Is `|` or a parameter of a closure at `q`?
    fn is_of_closure(&self, q: u32) -> bool {
        let g = self.g;
        q < crate::X0 && (g.tok(q) == k::OR || matches!(g.tok(q - 1), k::OR | k::COMMA) && g.tok(q).kind() == k::IDENT)
    }

    /// Does rustc ask for an impl of trait `tr` before it says that a type is not known?
    fn tells_types(&self, tr: TraitId) -> bool {
        let name = self.g.name(self.g.traits[tr].name);
        !matches!(name, "Sized" | "Fn" | "FnMut" | "FnOnce" | "Send" | "Sync" | "Future" | "IntoFuture")
    }
    /// The trait that a parameter has to implement.
    fn bound_of(&self, x: &Origin) -> Option<TraitId> {
        let g = self.g;
        let f = (dk(x.owner) == d::FN).then(|| &g.fns[FnId::of(x.owner)])?;
        let is_of_param = |b: &&Bound| b.tr.is_trait() && b.args == Ty::param(x.param);
        let is_told = |b: &&Bound| self.tells_types(b.tr.expect_trait());
        g.bounds
            .slice(f.b0, f.nb as usize)
            .iter()
            .filter(is_of_param)
            .find(is_told)
            .and_then(|b| b.tr.as_trait())
    }
    fn each_unsolved(&self, ty: Ty, f: &mut dyn FnMut(Ty)) {
        let ty = self.sh(ty);
        if !ty.is_local() {
            return;
        }
        if mods(ty) != 0 {
            return self.each_unsolved(self.der(ty).1, f);
        }
        match self.lk(ty) {
            Lt::Var => f(ty),
            Lt::App(_, from) | Lt::Tuple(from) => {
                self.telems(from).for_each(|x| self.each_unsolved(x, f));
            }
            Lt::Array(el, _) | Lt::Slice(el) => self.each_unsolved(el, f),
            _ => {}
        }
    }
    /// `<A>` of the bound with these arguments, `Self` first.
    fn trargs_text(&self, tr: TraitId, args: Ty) -> String {
        if self.g.traits[tr].np < 2 {
            return String::new();
        }
        let all: Vec<String> = match self.lk_any(args) {
            Lt::Tuple(from) => self.telems(from).skip(1).map(|x| self.tn(x)).collect(),
            _ => vec![],
        };
        crate::wording::listed(&all)
    }
    /// Is the name at `q` one of a fn, and not of a variant?
    fn is_fn_name(&self, q: u32) -> bool {
        self.g
            .name(self.g.tok(q).payload())
            .starts_with(|c: char| c.is_lowercase() || c == '_')
    }
    fn described(&self, owner: Def, is_method: bool) -> (&'static str, String) {
        let g = self.g;
        if dk(owner) == d::FN {
            let f = &g.fns[FnId::of(owner)];
            let kind = if is_method {
                "method"
            } else if !f.home.is_own() || f.self_ty != Ty::NONE && f.self_ty != t::UNIT {
                "associated function"
            } else {
                "function"
            };
            return (kind, g.name(f.name).into());
        }
        let a = &g.adts[AdtId::of(owner)];
        (if a.is_enum() { "enum" } else { "struct" }, g.name(a.name).into())
    }
    /// `e`, told of a variable: how to give it a type.
    fn of_variable(&self, e: CompileError) -> CompileError {
        let g = self.g;
        let mut at = e.tok;
        if at >= crate::X0 {
            return e;
        }
        if g.tok(at) == k::OR {
            let end = (at + 1..).find(|q| g.tok(*q) == k::OR).unwrap();
            let open = self
                .let_types
                .iter()
                .find(|x| (at..end).contains(&x.0) && self.unsolved_in(x.1).is_some());
            at = open.map_or(at, |x| x.0);
        } else if g.tok(at) == k::SEMI {
            at -= 1;
        }
        let mut e = CompileError { tok: at, ..e };
        if g.tok(at - 1) == k::DOT {
            // A method of a variable.
            if let Some(declared) = self.declared(at - 2) {
                e = CompileError::new(declared, e.msg).beside(at - 2, Extent::Token, KNOWN);
                at = declared;
            }
        }
        let start = (1..=at)
            .rev()
            .find(|q| matches!(g.tok(*q).kind(), k::SEMI | k::LC | k::RC) || g.tok(*q) == kw(s::LET));
        let of_let = start.filter(|q| g.tok(*q) == kw(s::LET));
        if let Some(colon) = of_let.and_then(|start| (start..at).find(|q| g.tok(*q) == k::COLON)) {
            if g.tok(g.skip_ty(colon + 1)) == k::SEMI {
                return CompileError { tok: colon + 1, ..e }
                    .marking(Extent::Type)
                    .label("cannot infer type");
            }
        }
        if g.tok(at).kind() != k::IDENT {
            return e;
        }
        let help = |text: String| Remark {
            level: "help",
            text,
            ways: vec![vec![Edit::behind(at, format!(": {TYPE}"))]],
            applicability: Applicability::HasPlaceholders,
            ..Remark::default()
        };
        let (before, behind) = (g.tok(at - 1), g.tok(at + 1));
        let is_let = before == kw(s::LET) || before == kw(s::MUT) && g.tok(at - 2) == kw(s::LET);
        if is_let && matches!(behind, k::EQ | k::SEMI) {
            let name = g.name(g.tok(at).payload());
            return e.remark(help(format!("consider giving `{name}` an explicit type")));
        }
        if matches!(before, k::OR | k::COMMA) && matches!(behind, k::OR | k::COMMA) {
            let e = match self.p {
                // Where it is used as a type that has methods or fields.
                p if p > at && p < crate::X0 => {
                    // How far that is marked, from where on.
                    let marked = |q: u32| {
                        let is_read = g.tok(q - 1) == k::STAR && !crate::spans::ends_operand(g.tok(q - 2));
                        match g.tok(q + 1) {
                            next if next == k::DOT || next.kind() == k::LB => Some((q, Extent::Token)),
                            _ if is_read => Some((q - 1, Extent::UpTo(q + 1))),
                            _ => None,
                        }
                    };
                    let used = (at + 2..p).rev().filter(|q| g.tok(*q) == g.tok(at)).find_map(marked);
                    let used = used.filter(|_| e.more.is_none());
                    used.map_or_else(|| e.clone(), |(q, extent)| e.clone().beside(q, extent, KNOWN))
                }
                _ => e,
            };
            return e.remark(help("consider giving this closure parameter an explicit type".into()));
        }
        e
    }
}
