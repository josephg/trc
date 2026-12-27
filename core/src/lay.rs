//! From what the text of a type says (said.rs) to the lifetimes in the places of the type as it is: an alias, `Self`
//! and an associated type are replaced by what they stand for, by going into their trees, never by reading a text
//! again.
use super::{
    lifetimes::{own_lifes, own_list, slot, Pat, Sig, Slot, BOUND, PROJ, STATIC, UNKNOWN},
    said::{Life, Node, Of, Writer},
    *,
};
use crate::lex::Token;
use std::rc::Rc;

/// The tree of one type among the nodes of an item.
#[derive(Clone)]
pub(super) struct Tree {
    nodes: Rc<[Node]>,
    from: usize,
}
impl Tree {
    fn node(&self) -> Option<Node> {
        self.nodes.get(self.from).copied()
    }
    /// What stands behind it.
    fn next(&self) -> Tree {
        let n = match self.node() {
            Some(Node::Type { nodes, .. }) => nodes as usize,
            _ => 1,
        };
        Tree { nodes: self.nodes.clone(), from: self.from + n }
    }
    /// The lifetime of an object that says so.
    fn lasts(&self) -> Option<Life> {
        let Some(Node::Type { nodes, .. }) = self.node() else {
            return None;
        };
        let end = self.from + nodes as usize;
        let mut at = Tree { nodes: self.nodes.clone(), from: self.from + 1 };
        while at.from < end {
            if let Some(Node::Lasts(x)) = at.node() {
                return Some(x);
            }
            at = at.next();
        }
        None
    }
    /// What is in it: lifetimes and types, in the order of the text.
    fn parts(&self) -> (Vec<Life>, Vec<Tree>) {
        let Some(Node::Type { nodes, .. }) = self.node() else {
            return (vec![], vec![]);
        };
        let end = self.from + nodes as usize;
        let mut at = Tree { nodes: self.nodes.clone(), from: self.from + 1 };
        let (mut lifes, mut types) = (vec![], vec![]);
        while at.from < end {
            match at.node() {
                Some(Node::Life(x)) => lifes.push(x),
                Some(Node::Lasts(_)) => {}
                _ => types.push(at.clone()),
            }
            at = at.next();
        }
        (lifes, types)
    }
}
/// What a lifetime in a tree stands for.
#[derive(Clone, Copy, Debug)]
struct Region {
    life: Life,
    is: u32,
}
/// What the names in a tree mean.
struct Scope<'a> {
    lifes: Vec<Region>,
    /// What an alias is given for its parameters: a tree, and what the names in that mean.
    types: Vec<(Tree, &'a Scope<'a>)>,
    /// Around a `for<..>` or a pointer to a fn.
    around: Option<&'a Scope<'a>>,
    /// One that is left out is bound by the type itself.
    binds: bool,
    /// Of an alias with an `impl Trait`: that may have any lifetime of the alias, and without one none.
    of_alias: bool,
}
impl Scope<'_> {
    fn of(lifes: Vec<Region>) -> Self {
        Scope { lifes, types: vec![], around: None, binds: false, of_alias: false }
    }
}
/// What a signature is laid out with.
struct Laying {
    /// How many lifetimes have a number.
    n: u32,
    /// Those of the parameters, each once, for the one that the result leaves out.
    inputs: Vec<u32>,
    /// What that means, once the result is read.
    result: Option<Option<u32>>,
    /// The header of the impl around it, and what its lifetimes are.
    this: Option<(Rc<HeaderTrees>, Vec<Region>)>,
    im: Option<usize>,
    /// The trait that the impl is of.
    of: Option<TraitId>,
    /// Of a fn of a trait: that, and what its lifetimes are.
    within: Option<(TraitId, Vec<u32>)>,
    me: Ty,
}
/// Why a type cannot be laid out yet.
type Gap = &'static str;
/// The trees of an impl's header.
pub struct HeaderTrees {
    this: Tree,
    /// The lifetimes and types that the trait is given.
    of_trait: Option<Tree>,
    /// How many lifetimes it leaves out.
    left_out: u32,
}
/// The trees of a signature.
pub struct SigTrees {
    params: Vec<Tree>,
    ret: Option<Tree>,
}
/// An alias: its tree, and the names of its lifetimes in their order.
pub(super) type AliasTree = (Tree, Vec<u32>);

impl Fx<'_> {
    /// Reads what `f` reads with its trees: each type is one.
    fn trees_of(&mut self, params: bool, f: impl FnOnce(&mut Self) -> Option<()>) -> Option<Vec<Tree>> {
        self.trees = Writer::writing(params);
        let r = guard(|| f(self)).unwrap_or_else(|e| {
            eprintln!("BOTH while reading: {} at {}", e.msg, self.g.tok_text(self.t()));
            None
        });
        let nodes: Rc<[Node]> = std::mem::take(&mut self.trees).nodes.into();
        r?;
        let mut l = vec![];
        let mut at = Tree { nodes, from: 0 };
        while at.node().is_some() {
            l.push(at.clone());
            at = at.next();
        }
        Some(l)
    }
    /// The parameters and the result of fn `f`.
    fn sig_trees(&mut self, f: u32) -> Option<SigTrees> {
        let g = self.g;
        let fun = &g.fns[f as usize];
        let mut with_result = false;
        let mut l = self
            .read_in(fun.module, |fx| {
                fx.enter_fn(fun);
                fx.trees_of(false, |fx| {
                    let end = fx.p + fx.t().payload();
                    fx.p += 1;
                    let mut first = fun.has_self;
                    while fx.p < end {
                        if fx.t() == k::HASH {
                            fx.param_attrs(end);
                            continue;
                        }
                        if fx.t() == k::DOT2 {
                            break;
                        }
                        if std::mem::take(&mut first) {
                            fx.self_tree();
                        } else {
                            if g.colon(fx.p, end) {
                                fx.skip_to(k::COLON);
                                fx.p += 1;
                            }
                            fx.ty_unsized();
                        }
                        if !fx.eat(k::COMMA) && fx.p != end {
                            eprintln!("BOTH stops at {}", fx.g.tok_text(fx.t()));
                            return None;
                        }
                    }
                    fx.p = end + 1;
                    if fx.t() == k::ARROW {
                        with_result = true;
                        fx.p += 1;
                        fx.ty_unsized();
                    }
                    Some(())
                })
            })
            .flatten()?;
        let ret = if with_result { l.pop() } else { None };
        Some(SigTrees { params: l, ret })
    }
    /// `&'a mut self`, `self: T`.
    fn self_tree(&mut self) {
        let refers = self.t() == k::AND;
        if refers {
            self.a_node(|fx| {
                fx.p += 1;
                if fx.t().kind() == k::LIFE {
                    fx.life();
                } else {
                    fx.trees.life(Life::LeftOut);
                }
                fx.eat(kw(s::MUT));
                fx.a_node(|fx| {
                    fx.p += 1;
                    fx.trees.is(Of::This);
                    t::UNIT
                })
            });
            return;
        }
        self.eat(kw(s::MUT));
        self.p += 1;
        if self.eat(k::COLON) {
            self.ty_unsized();
        } else {
            self.a_node(|fx| {
                fx.trees.is(Of::This);
                t::UNIT
            });
        }
    }
    fn alias_tree(&mut self, a: u32) -> Option<Rc<AliasTree>> {
        if let Some(x) = self.tl.known.alias_trees.get(&a) {
            return x.clone();
        }
        let x = self.g.aliases[a as usize];
        let l = self
            .read_in(x.module, |fx| {
                fx.reset();
                (fx.p, fx.module, fx.pl) = (x.tok, x.module, x.gt);
                fx.generics(x.gt & !GC, 0, false);
                fx.trees_of(true, |fx| {
                    fx.ty_unsized();
                    Some(())
                })
            })
            .flatten();
        let names = if x.lt == 0 { vec![] } else { own_lifes(self.g, x.lt) };
        let r = l.and_then(|mut l| Some(Rc::new((l.pop()?, names))));
        self.tl.known.alias_trees.insert(a, r.clone());
        r
    }
    /// The header of impl `im`: what it is for, and the trait. Each lifetime that is left out in it has a number.
    fn header_trees(&mut self, im: usize) -> Option<Rc<HeaderTrees>> {
        if let Some(x) = self.tl.known.header_trees.get(&im) {
            return x.clone();
        }
        let g = self.g;
        let x = g.impl_at(im);
        let r = self
            .read_in(x.module, |fx| {
                fx.reset();
                fx.module = x.module;
                if x.gt != 0 {
                    fx.generics(x.gt, 0, false);
                }
                fx.p = if x.for_tok != 0 { x.for_tok + 1 } else { x.ty_tok };
                let l = fx.trees_of(false, |fx| {
                    let me = fx.ty_unsized();
                    if x.for_tok != 0 {
                        fx.p = x.ty_tok;
                        fx.self_ty = me;
                        fx.a_node(|fx| {
                            fx.trait_ref(me);
                            fx.trees.is(Of::Parts);
                            t::UNIT
                        });
                    }
                    Some(())
                })?;
                let mut nodes = l.first()?.nodes.to_vec();
                let mut left_out = 0;
                for x in &mut nodes {
                    if *x == Node::Life(Life::LeftOut) {
                        *x = Node::Life(Life::Header(left_out));
                        left_out += 1;
                    }
                }
                let this = Tree { nodes: nodes.into(), from: 0 };
                let of_trait = (x.for_tok != 0).then(|| this.next());
                Some(HeaderTrees { this, of_trait, left_out })
            })
            .flatten()
            .map(Rc::new);
        self.tl.known.header_trees.insert(im, r.clone());
        r
    }
    fn region_of(&mut self, x: Life, scope: &Scope, w: &mut Laying) -> u32 {
        let mut at = Some(scope);
        let mut own = true;
        let r = match x {
            Life::Static => STATIC,
            Life::LeftOut if scope.binds => return BOUND,
            Life::LeftOut => match w.result {
                Some(r) => return r.unwrap_or(UNKNOWN),
                None => {
                    w.n += 1;
                    w.n
                }
            },
            Life::Object => return UNKNOWN,
            Life::Named(_) | Life::Header(_) => loop {
                // One that nothing around declares is that of a `for<..>` which the type begins with.
                let Some(s) = at else { return BOUND };
                if let Some(r) = s.lifes.iter().find(|r| r.life == x) {
                    break r.is;
                }
                own = false;
                at = s.around;
            },
        };
        let _ = own;
        if w.result.is_none() && r < BOUND && !w.inputs.contains(&r) {
            w.inputs.push(r);
        }
        r
    }
    /// Puts the lifetimes of the type `t`, whose text is `tree`, behind those in `out`.
    /// `object`: how long an object lives that does not say so.
    fn lay(
        &mut self,
        t: Ty,
        tree: &Tree,
        scope: &Scope,
        object: u32,
        w: &mut Laying,
        out: &mut Pat,
    ) -> Result<(), Gap> {
        let g = self.g;
        let Some(Node::Type { of, .. }) = tree.node() else {
            let from = out.l.len();
            self.unknown(t, &mut out.l, &mut out.tys);
            return if out.l[from..].contains(&UNKNOWN) {
                Err("places without a word")
            } else {
                Ok(())
            };
        };
        let (lifes, types) = tree.parts();
        match of {
            Of::Same => match types.first() {
                Some(tree) => self.lay(t, tree, scope, object, w, out),
                None => Err("nothing in brackets"),
            },
            Of::Param(i) => match scope.types.get(i as usize) {
                Some((tree, scope)) => self.lay(t, &tree.clone(), scope, object, w, out),
                None => Err("parameter"),
            },
            Of::Parts => {
                let o = self.opened(t);
                if o.open {
                    eprintln!("BOTH while reading: `{}` is open", self.tn(t));
                    return Err("parts of an open type");
                }
                if let ([x, y], true, [tree]) = (&lifes[..], mods(t) != 0, &types[..]) {
                    // `&&T` is one token.
                    let (x, y) = (self.region_of(*x, scope, w), self.region_of(*y, scope, w));
                    out.l.extend([x, y]);
                    let to = g.deref(g.deref(t).1).1;
                    return self.lay(to, tree, scope, y, w, out);
                }
                if lifes.len() != o.n as usize {
                    eprintln!("BOTH while reading: `{}` has {} of {} lifetimes", self.tn(t), lifes.len(), o.n);
                    return Err("number of lifetimes");
                }
                let mut within = STATIC;
                for x in lifes {
                    let r = self.region_of(x, scope, w);
                    out.l.push(r);
                    // Behind a reference an object lives as long as that.
                    if mods(t) != 0 {
                        within = r;
                    }
                }
                if types.len() > o.parts.len() {
                    eprintln!("BOTH while reading: `{}` has {} of {} parts", self.tn(t), types.len(), o.parts.len());
                    return Err("number of types");
                }
                for (i, t) in o.parts.iter().enumerate() {
                    if let Some(tree) = types.get(i) {
                        self.lay(*t, tree, scope, within, w, out)?;
                        continue;
                    }
                    let from = out.l.len();
                    self.unknown(*t, &mut out.l, &mut out.tys);
                    if out.l[from..].contains(&UNKNOWN) {
                        return Err("default with places");
                    }
                }
                Ok(())
            }
            Of::Alias(a) => {
                let Some(alias) = self.alias_tree(a) else {
                    return Err("alias not read");
                };
                let given: Vec<u32> = lifes.iter().map(|x| self.region_of(*x, scope, w)).collect();
                let lifes = alias.1.iter().zip(given);
                let lifes = lifes.map(|(name, is)| Region { life: Life::Named(*name), is }).collect();
                let types = types.into_iter().map(|x| (x, scope)).collect();
                self.lay(
                    t,
                    &alias.0,
                    &Scope { lifes, types, around: None, binds: false, of_alias: true },
                    STATIC,
                    w,
                    out,
                )
            }
            Of::This => match w.this.clone() {
                Some((header, lifes)) => self.lay(t, &header.this, &Scope::of(lifes), STATIC, w, out),
                None => {
                    self.unknown(t, &mut out.l, &mut out.tys);
                    Ok(())
                }
            },
            Of::Pointer => {
                let Tk::FnPtr(e, _) = (if mods(t) == 0 { g.tys[t as usize] } else { Tk::Prim }) else {
                    return Err("no pointer");
                };
                let bound = |x: &Life| Region { life: *x, is: BOUND };
                let inner = Scope {
                    lifes: lifes.iter().map(bound).collect(),
                    types: vec![],
                    around: Some(scope),
                    binds: true,
                    of_alias: false,
                };
                let l = g.tuple_of(e).to_vec();
                for (t, tree) in l.iter().zip(&types) {
                    self.lay(*t, tree, &inner, STATIC, w, out)?;
                }
                Ok(())
            }
            Of::Item { it, args } => self.lay_item(t, (it, args), tree, scope, w, out),
            Of::Object => self.lay_object(t, tree, scope, object, w, out),
            // What it captures is asked for where the fn is called.
            Of::Hidden => {
                let from = out.l.len();
                self.unknown(t, &mut out.l, &mut out.tys);
                if scope.of_alias && scope.lifes.is_empty() {
                    out.l[from..].iter_mut().filter(|x| **x == UNKNOWN).for_each(|x| *x = STATIC);
                }
                Ok(())
            }
        }
    }
    /// `dyn Tr<'a, T> + 'b`.
    fn lay_object(
        &mut self,
        t: Ty,
        tree: &Tree,
        scope: &Scope,
        object: u32,
        w: &mut Laying,
        out: &mut Pat,
    ) -> Result<(), Gap> {
        let g = self.g;
        let Some(tr) = self.object_of(t) else {
            return Err("object without a trait");
        };
        let (lifes, types) = tree.parts();
        let o = self.opened(t);
        let own = tree.lasts().map(|x| self.region_of(x, scope, w));
        let own = own.unwrap_or(match self.trait_lives(tr, 0) {
            0 => object,
            1 => STATIC,
            _ => return Err("object of a trait with a lifetime"),
        });
        out.l.push(own);
        if o.n as usize != 1 + lifes.len() {
            return Err("lifetimes of an object");
        }
        let calls = is_fn_trait(tr);
        // What the trait is given is one type: a tuple if there are several, and of `Fn(A) -> B` that of `(A,)` and
        // `B`.
        let one = o.parts.first().copied().unwrap_or(t::UNIT);
        let inner = Scope { lifes: vec![], types: vec![], around: Some(scope), binds: calls, of_alias: false };
        for x in lifes {
            let r = self.region_of(x, &inner, w);
            out.l.push(r);
        }
        let several = one == t::UNIT || mods(one) == 0 && matches!(g.tys[one as usize], Tk::Tuple(..));
        let mut parts = if several && (calls || types.len() != 1) {
            g.tuple_of(one).to_vec()
        } else {
            vec![one]
        };
        if calls {
            let [takes, gives] = parts[..] else {
                return Err("object of a closure");
            };
            parts = g.tuple_of(takes).to_vec();
            if types.len() > parts.len() || gives != t::UNIT {
                parts.push(gives);
            }
        }
        if parts.len() != types.len() {
            return Err("types of an object");
        }
        for (t, tree) in parts.iter().zip(&types) {
            self.lay(*t, tree, &inner, STATIC, w, out)?;
        }
        Ok(())
    }
    /// `<Q as Tr<'a, X>>::Item<'b, Y>`, `T::Item<'b>` or `Self::Item`, which is `t`.
    fn lay_item(
        &mut self,
        t: Ty,
        (it, args): (u32, Ty),
        tree: &Tree,
        scope: &Scope,
        w: &mut Laying,
        out: &mut Pat,
    ) -> Result<(), Gap> {
        let g = self.g;
        // The impl around it may say itself what it is.
        let t = match self.item_of_impl(it, args) {
            Some(is) if g.own_life_count(it) == 0 && g.atys[it as usize].np == 0 => is,
            _ if t & LOCAL == 0 && g.hasj(t) => self.nz(t),
            _ => t,
        };
        let x = &g.atys[it as usize];
        let tr = g.trait_of(it);
        let (args, more) = if x.np == 0 {
            (args, vec![])
        } else {
            let l = g.tuple_of(args);
            (l[0], g.tuple_of(l[1]).to_vec())
        };
        let of = g.trargs(tr, &args).to_vec();
        let (lifes, trees) = tree.parts();
        // Its own come last.
        let own = lifes
            .len()
            .checked_sub(g.own_life_count(it) as usize)
            .ok_or("own lifetimes of an item")?;
        let own_types = trees.len().checked_sub(more.len()).ok_or("own types of an item")?;
        let mut regions: Vec<u32> = lifes.iter().map(|x| self.region_of(*x, scope, w)).collect();
        let lent = regions.split_off(own);
        // `Self::Item` in an impl of that trait: what the header gives it.
        let header = w.this.clone().filter(|_| own_types == 0 && w.of == Some(tr) && of[0] == w.me);
        let given = header.and_then(|(header, lifes)| Some((header.of_trait.clone()?, lifes)));
        if let Some((_, own)) = w.within.as_ref().filter(|x| x.0 == tr && own_types == 0 && of[0] == t::PARAM0) {
            regions = own.clone();
        }
        let mut of_trait = vec![];
        if let Some((tree, lifes)) = &given {
            let scope = Scope::of(lifes.clone());
            let (l, types) = tree.parts();
            if regions.is_empty() {
                regions = l.iter().map(|x| self.region_of(*x, &scope, w)).collect();
            }
            of_trait = types;
        }
        regions.resize(g.trait_life_count(it) as usize, UNKNOWN);
        let mut pats = vec![];
        for (i, t) in of.iter().enumerate() {
            let from = out.l.len();
            match trees[..own_types].get(i) {
                Some(tree) => self.lay(*t, tree, scope, STATIC, w, out)?,
                // `Self::Item` in an impl.
                None if i == 0 && w.this.is_some() && *t == w.me => {
                    let (header, lifes) = w.this.clone().ok_or("no impl")?;
                    self.lay(*t, &header.this, &Scope::of(lifes), STATIC, w, out)?;
                }
                None if i > 0 && of_trait.len() >= i => {
                    let lifes = given.as_ref().ok_or("no trait")?.1.clone();
                    self.lay(*t, &of_trait[i - 1], &Scope::of(lifes), STATIC, w, out)?;
                }
                None => self.unknown(*t, &mut out.l, &mut out.tys),
            }
            pats.push(out.l.split_off(from));
        }
        let mut lists = vec![];
        for (t, tree) in more.iter().zip(&trees[own_types..]) {
            let from = out.l.len();
            self.lay(*t, tree, scope, STATIC, w, out)?;
            lists.push((*t, out.l.split_off(from)));
        }
        let o = self.opened(t);
        if o.open && matches!(g.tys[(t & BASE) as usize], Tk::Proj(x, _) if x == it && mods(t) == 0) {
            // It stays what it is: first its own lifetimes, then those of the trait, then those in the types.
            out.l.push(PROJ | out.tys.len() as u32);
            out.tys.push(t);
            let within = pats.iter().chain(lists.iter().map(|x| &x.1)).flatten();
            let within = within.filter(|x| matches!(slot(**x), Slot::Region(_)));
            let mut l: Vec<u32> = lent.iter().chain(&regions).chain(within).copied().collect();
            l.resize(o.n as usize, UNKNOWN);
            out.l.extend(l);
            return Ok(());
        }
        self.start_record(&[], w.im);
        let tys = std::mem::take(&mut out.tys);
        let l = self.with_types(tys, |fx| fx.by_impl(it, &of, &regions, pats, &lent, lists, 0));
        let (l, tys) = l;
        out.tys = tys;
        self.end_record();
        out.l.extend(l.ok_or("item that no impl gives")?);
        Ok(())
    }
    /// The lifetimes in the parameters and the result of fn `f`, from their trees.
    fn laid_sig(&mut self, f: u32) -> Result<(Vec<Pat>, Pat), Gap> {
        let g = self.g;
        let fun = &g.fns[f as usize];
        let trees = self.sig_trees(f).ok_or("signature not read")?;
        let im = (fun.imp as usize).checked_sub(1);
        let mut w = Laying {
            n: 0,
            inputs: vec![],
            result: None,
            this: None,
            im,
            of: None,
            within: None,
            me: fun.self_ty,
        };
        let mut names = vec![];
        let own = match im {
            Some(i) => g.impl_at(i).lt,
            None => fun.of_trait().map_or(0, |tr| g.traits[tr].lt),
        };
        let mine = if fun.gt != 0 { fun.gt } else { own_list(g, fun.sig) };
        for list in [own, mine & !GC] {
            if list != 0 {
                names.extend(own_lifes(g, list));
            }
        }
        let mut lifes: Vec<Region> = vec![];
        for name in names {
            w.n += 1;
            lifes.push(Region { life: Life::Named(name), is: w.n });
        }
        if let Some(im) = im {
            let header = self.header_trees(im).ok_or("header not read")?;
            let mut own = lifes.clone();
            for i in 0..header.left_out {
                w.n += 1;
                own.push(Region { life: Life::Header(i), is: w.n });
            }
            w.of = fun.home.as_impl().map(|im| g.timpls[im as usize].tr);
            w.this = Some((header, own));
        }
        w.within = fun
            .of_trait()
            .map(|tr| (tr, (1..=g.lifes_of(g.traits[tr].lt).len() as u32).collect()));
        let scope = Scope::of(lifes);
        let types = g.tylist.slice(fun.params as usize, fun.nparams as usize).to_vec();
        let mut params = vec![];
        for (t, tree) in types.iter().zip(&trees.params) {
            let mut p = Pat::default();
            self.lay(*t, tree, &scope, STATIC, &mut w, &mut p)?;
            params.push(p);
        }
        if params.len() != types.len() {
            return Err("number of parameters");
        }
        // Of `&self` the result has its lifetime, of a `self` with a type that of the only reference to `Self` in it;
        // else the only one there is.
        let mut of_self = vec![];
        if let (true, Some(p)) = (fun.has_self, params.first()) {
            self.refs_to_self(types[0], &p.l, fun.self_ty, &mut of_self);
        }
        w.result = Some(if let [x] = of_self[..] {
            Some(x)
        } else if let [x] = w.inputs[..] {
            Some(x)
        } else {
            None
        });
        let mut ret = Pat::default();
        match &trees.ret {
            Some(tree) if !fun.asyn => self.lay(fun.ret, tree, &scope, STATIC, &mut w, &mut ret)?,
            _ => self.unknown(fun.ret, &mut ret.l, &mut ret.tys),
        }
        Ok((params, ret))
    }
    /// Is the signature of fn `f` that was read by its text, `old`, the same as the one from its trees?
    #[cold]
    pub(super) fn compare_sig(&mut self, f: u32, old: &Sig) {
        let name = self.g.name(self.g.fns[f as usize].name).to_string();
        let fun = &self.g.fns[f as usize];
        // What holds in that fn says what its associated types are.
        let new = guard(|| {
            let laid = self.read_in(fun.module, |fx| {
                fx.enter_fn(fun);
                fx.assume_fn(fun);
                fx.laid_sig(f)
            });
            laid.unwrap_or(Err("not laid out"))
        });
        let (params, ret) = match new {
            Ok(Ok(x)) => x,
            Ok(Err(gap)) => return eprintln!("BOTH gap {gap}: {name}"),
            Err(e) => return eprintln!("BOTH error {}: {name}", e.msg),
        };
        // The numbers may be others, but one for one.
        let mut to: Vec<(u32, u32)> = vec![];
        let mut same = |a: &Pat, b: &Pat| {
            a.l.len() == b.l.len()
                && a.l.iter().zip(&b.l).all(|(x, y)| match (slot(*x), slot(*y)) {
                    (Slot::Region(x), Slot::Region(y)) if x != STATIC && x < BOUND && y != STATIC && y < BOUND => {
                        let known = to.iter().find(|p| p.0 == x || p.1 == y).copied();
                        known.unwrap_or_else(|| {
                            to.push((x, y));
                            (x, y)
                        }) == (x, y)
                    }
                    // Which of its own the type binds the type says as well.
                    (Slot::Region(x), Slot::Region(y)) => x == y || is_bound(x) && is_bound(y),
                    (x, y) => format!("{x:?}") == format!("{y:?}"),
                })
        };
        let olds = old.params.iter().chain([&old.ret]);
        let ok = params.len() == old.params.len() && params.iter().chain([&ret]).zip(olds).all(|(a, b)| same(a, b));
        if ok {
            eprintln!("BOTH same: {name}");
        } else {
            let l = |p: &[Pat], r: &Pat| p.iter().chain([r]).map(|p| p.l.clone()).collect::<Vec<_>>();
            eprintln!("BOTH differs: {name}: old {:?} new {:?}", l(&old.params, &old.ret), l(&params, &ret));
        }
    }
}
fn is_bound(x: u32) -> bool {
    x >= BOUND && x != UNKNOWN
}
