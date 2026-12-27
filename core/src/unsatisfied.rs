//! Methods and other items of a type that are there, but not for its arguments, as these do not have what the impl asks
//! for.
use super::*;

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
        self.ltl.get(asker.args + i).copied().unwrap_or(NONE)
    }
    /// Is `ty` a variable that was made one with another, from either side, when both were open?
    fn was_open(&self, ty: Ty) -> bool {
        let of_var = |ty: Ty| {
            let is_var = ty != NONE && ty & LOCAL != 0 && mods(ty) == 0;
            is_var.then(|| self.lt[(ty & (LOCAL - 1)) as usize])
        };
        let is_var = |ty: Ty| matches!(of_var(ty), Some(Lt::Link(_) | Lt::Var));
        let to_other = matches!(of_var(ty), Some(Lt::Link(to)) if is_var(to));
        to_other || is_var(ty) && self.lt.iter().any(|of| matches!(of, Lt::Link(to) if *to == ty))
    }
    /// The type of the impl, for the arguments that are known by now.
    fn type_of(&self, asker: &Asker) -> String {
        let g = self.g;
        let Tk::App(adt, first, count) = g.tys[(asker.of & BASE) as usize] else {
            return crate::wording::replace_params(&g.tyname(asker.of), |i| self.tn(self.arg_of(asker, i)));
        };
        let of_impl = g.tylist.slice(first as usize, count as usize);
        let args: Vec<Ty> = of_impl
            .iter()
            .map(|ty| match ty.wrapping_sub(t::PARAM0) {
                i if i < t::NPARAM => self.norm(self.arg_of(asker, i as usize), false),
                _ => *ty,
            })
            .collect();
        let shown = args.len() - g.by_default(adt, &args);
        g.name_of_adt(adt, &args[..shown].iter().map(|ty| self.tn(*ty)).collect::<Vec<_>>())
    }
    /// `Type: Trait<..>`
    fn bound_text(&self, tr: TraitId, a: Ty) -> String {
        let (g, me) = (self.g, self.trself(tr, a));
        let others: Vec<Ty> = match self.lk_any(self.sh(a)) {
            Lt::Tuple(first, n) if g.traits[tr].np > 1 => {
                (1..n).map(|i| self.norm(self.telem(self.sh(a), first, i), false)).collect()
            }
            _ => vec![],
        };
        let others: Vec<String> = g
            .written_args(tr, self.norm(me, false), &others)
            .iter()
            .map(|ty| self.tn(*ty))
            .collect();
        format!("{}: {}{}", self.tn(me), g.name(g.traits[tr].name), crate::wording::listed(&others))
    }
    /// Has the type of `e`, or what it derefs to, a method `name` but for the bounds of its impl?
    #[cold]
    pub(super) fn bounds_hide(&mut self, e: E, name: u32) -> bool {
        let g = self.g;
        let types = guard(|| self.steps(e)).unwrap_or_default();
        types.into_iter().any(|ty| {
            let mut own = vec![];
            if let Some(a) = self.adt_of(ty) {
                own.push(g.names.get(Owner::of_type(g.adts[a as usize].ty), name).val as Def);
            }
            while let Some(x) = own.pop() {
                if x.is_some() && dk(x) == d::CANDS {
                    let Cand { def, next } = g.cands[di(x)];
                    own.push(def);
                    own.extend((next != 0).then(|| mkdef(d::CANDS, next - 1)));
                } else if x.is_some() && dk(x) == d::FN {
                    let f = &g.fns[FnId::of(x)];
                    if f.has_self && f.nib != 0 && self.may_be(f.self_ty, ty) && !self.reaches(f, ty) {
                        return true;
                    }
                }
            }
            let head = self.head(ty);
            // What is derived of these two is in no list.
            let is_derived = self.adt_of(ty).is_some_and(|a| g.adts[a as usize].derive & 3 != 0);
            let mut named = self.named_here(name);
            while let Some((tr, item)) = named.next(g) {
                let is_method = dk(item) == d::FN && g.fns[FnId::of(item)].has_self;
                if !is_method || g.traits[tr].np != 1 || !self.is_in_scope(tr) {
                    continue;
                }
                let mut impls = g.impls_for(tr, head, || None);
                if is_derived && tr == CLONE {
                    return true;
                }
                while let Some((_, im)) = impls.next(g) {
                    if im.nb != 0 && self.may_be(im.args, ty) {
                        return true;
                    }
                }
            }
            false
        })
    }
}
