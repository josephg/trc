//! From what the text of a type says (said.rs) to the lifetimes in the places of the type as it is: an alias, `Self`
//! and an associated type are replaced by what they stand for, by going into their trees, never by reading a text
//! again.
use super::{
    lifetimes::{
        alone, impl_end, own_lifes, own_list, say_of, slot, Ask, Head, Hides, Needs, Pat, Sig, Slot, BOUND, PERHAPS,
        PROJ, STATIC, UNKNOWN,
    },
    said::{Demand, Hidden, Is, Life, Node, Of, Tree, Whose, Writer},
    slots::Input,
    *,
};
use crate::lex::Token;
use std::rc::Rc;

/// What a lifetime in a tree stands for.
#[derive(Clone, Copy, Debug)]
struct Region {
    life: Life,
    is: u32,
}
/// What a lifetime that is left out is.
#[derive(Clone, Copy, PartialEq)]
enum Binds {
    /// One of the item.
    No,
    /// Bound by the type itself, a pointer or an object, which says which one.
    Type,
    /// In the result of such a type: the only one that its arguments name, which the type does not bind.
    Around(u32),
    /// Bound by the demand: each has a number.
    Demand,
}
impl Binds {
    /// Within the arguments or the result of something that is called.
    fn in_call(self) -> bool {
        self != Binds::No
    }
    fn by_type(self) -> bool {
        matches!(self, Binds::Type | Binds::Around(_))
    }
}
/// What an alias, struct .. is given for its parameters.
struct Given<'a> {
    /// A tree, and what the names in that mean.
    trees: Vec<(Tree, &'a Scope<'a>)>,
    types: Vec<Ty>,
    /// What is left out has these.
    defaults: Defaults,
    is_alias: bool,
}
/// Of each parameter of an item its default, with the type in terms of those before it.
type Defaults = Rc<Vec<Option<(Ty, Tree)>>>;
/// What the names in a tree mean.
struct Scope<'a> {
    lifes: Vec<Region>,
    /// Of the tree of an alias or of a default: what the parameters in it stand for.
    given: Option<Given<'a>>,
    /// Around a `for<..>` or a pointer to a fn.
    around: Option<&'a Scope<'a>>,
    binds: Binds,
    /// The names are those of the signature itself, not of an alias or a header: only what stands there counts for the
    /// lifetime that the result leaves out.
    here: bool,
}
impl<'a> Scope<'a> {
    /// The one with parameters around it.
    fn with_given(&self) -> Option<(&Self, &Given<'a>)> {
        let mut at = self;
        loop {
            if let Some(x) = &at.given {
                return Some((at, x));
            }
            at = at.around?;
        }
    }
    /// For the result of a type with arguments that has named `takes` in these.
    fn gives(&self, takes: &[u32]) -> Scope<'_> {
        let one = takes.first().filter(|x| **x != NONE && takes.iter().all(|y| y == *x));
        let binds = one.map_or(Binds::Type, |x| Binds::Around(*x));
        Scope {
            lifes: self.lifes.clone(),
            given: None,
            around: self.around,
            binds,
            here: self.here,
        }
    }
    fn within(around: &'a Scope<'a>, lifes: Vec<Region>, binds: Binds) -> Self {
        Scope { lifes, given: None, around: Some(around), binds, here: around.here }
    }
    fn of(lifes: Vec<Region>) -> Self {
        Scope { lifes, given: None, around: None, binds: Binds::No, here: false }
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
    /// The names of the fn that each use may take as it likes.
    late: Vec<u32>,
    /// What the header says: `Self: Tr<'a, X>`; of a fn of a trait that trait.
    of: Option<Ask>,
    me: Ty,
    /// What the type with arguments that is laid out has named so far in these: `NONE` for one that it binds.
    takes: Vec<u32>,
    /// Of the demand that is laid out: how many lifetimes it binds, those of `Fn(..)`, and what its result leaves out.
    bound: u32,
    /// As in `Record`.
    among: Vec<(u32, u32)>,
    bound_in: Vec<u32>,
    /// Those of a `for<..>` that has no node.
    bound_names: Vec<Region>,
    /// What is laid out next is the whole type of a parameter.
    whole_param: bool,
    bound_out: Option<Option<u32>>,
}
impl Laying {
    fn new(im: Option<usize>, me: Ty) -> Self {
        Laying {
            n: 0,
            inputs: vec![],
            result: None,
            this: None,
            im,
            late: vec![],
            of: None,
            me,
            takes: vec![],
            bound: 0,
            among: vec![],
            bound_in: vec![],
            bound_names: vec![],
            whole_param: false,
            bound_out: None,
        }
    }
    /// The list `l` stands in the arguments of what binds with numbers.
    fn takes_in(&mut self, l: &[u32]) {
        for x in l.iter().filter(|x| is_region(x)) {
            if !self.bound_in.contains(x) {
                self.bound_in.push(*x);
            }
        }
    }
    /// The one that its result leaves out.
    fn only_bound(&self) -> Option<u32> {
        if let [x] = self.bound_in[..] {
            Some(x)
        } else {
            None
        }
    }
    /// The next numbers for these.
    fn number(&mut self, l: impl Iterator<Item = Life>, to: &mut Vec<Region>) {
        for life in l {
            self.n += 1;
            to.push(Region { life, is: self.n });
        }
    }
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
    /// The names of its lifetimes.
    names: Vec<u32>,
    demands: Vec<Demand>,
    /// By name the associated types that it gives.
    items: Vec<ItemTree>,
}
/// `type Item<'a, T> = ..` in an impl.
struct ItemTree {
    name: u32,
    ty: Ty,
    tree: Tree,
    /// Its own lifetimes.
    names: Vec<u32>,
    /// Each `impl Trait` in it.
    hidden: Vec<Hidden>,
}
/// The trees of a signature.
pub(super) struct SigTrees {
    params: Vec<Tree>,
    ret: Option<Tree>,
    demands: Vec<Demand>,
    /// Each `impl Trait` in the result.
    hidden: Vec<Hidden>,
}
/// What the demands of an item say, in its numbers.
#[derive(Default)]
struct Said {
    /// As in `Sig`, each with its own lifetimes.
    asks: Vec<Ask>,
    outlives: Vec<(u32, u32)>,
    types: Vec<(Ty, u32)>,
    lasting: Vec<(Ty, Vec<u32>, u32)>,
    of: Vec<lifetimes::Of>,
}
impl Said {
    fn add(&mut self, more: Said) {
        self.asks.extend(more.asks);
        self.outlives.extend(more.outlives);
        self.types.extend(more.types);
        self.lasting.extend(more.lasting);
        self.of.extend(more.of);
    }
}
/// The signature of a fn as its trees say it.
struct Laid {
    /// How many lifetimes it has, and what the result leaves out.
    n: u32,
    left_out: Option<Input>,
    me: Option<Pat>,
    of_impl: Option<Ask>,
    /// Of an `async fn`: what it says it gives.
    out: Option<Pat>,
    hides: Option<Hides>,
    /// Its lifetimes that have names, and those of the impl or trait around it.
    names: Vec<(u32, u32)>,
    params: Vec<Pat>,
    ret: Pat,
    said: Said,
}
/// An alias: its tree, and the names of its lifetimes in their order.
pub(super) struct AliasTree {
    tree: Tree,
    names: Vec<u32>,
    defaults: Defaults,
}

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
    fn sig_trees(&mut self, f: FnId) -> Option<SigTrees> {
        let g = self.g;
        let (mut demands, mut hidden) = (vec![], vec![]);
        let fun = &g.fns[f];
        let mut with_result = false;
        let mut l = self
            .read_in(fun.module, |fx| {
                fx.enter_fn(fun);
                fx.trees_of(false, |fx| {
                    let end = fx.p + fx.t().payload();
                    fx.p += 1;
                    fx.trees.demands = Some(vec![]);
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
                        fx.trees.gives = true;
                        fx.ty_unsized();
                    }
                    let nodes = fx.trees.nodes.len();
                    fx.trees.gives = false;
                    fx.read_demands(&heads(g, fun, end));
                    fx.trees.nodes.truncate(nodes);
                    demands = fx.trees.demands.take()?;
                    hidden = std::mem::take(&mut fx.trees.hidden);
                    Some(())
                })
            })
            .flatten()?;
        let ret = if with_result { l.pop() } else { None };
        Some(SigTrees { params: l, ret, demands, hidden })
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
        let defaults = self.defaults_of(x.gt, x.module);
        let r = l.and_then(|mut l| Some(Rc::new(AliasTree { tree: l.pop()?, names, defaults })));
        self.tl.known.alias_trees.insert(a, r.clone());
        r
    }
    /// The defaults of the parameters in the list at `gt` of an item in module `m`.
    fn defaults_of(&mut self, gt: u32, m: u32) -> Defaults {
        let mut l = vec![];
        if gt & !GC != 0 {
            self.g.generics(gt, |_, _| l.push(None));
        }
        for i in 0..l.len() {
            let Some(q) = self.default_at(gt, i as u32) else {
                continue;
            };
            l[i] = self
                .read_in(m, |fx| {
                    fx.reset();
                    fx.module = m;
                    fx.generics(gt & !GC, 0, false);
                    fx.p = q;
                    let mut t = t::UNIT;
                    let tree = fx.trees_of(true, |fx| {
                        t = fx.ty_unsized();
                        Some(())
                    });
                    Some((t, tree?.pop()?))
                })
                .flatten();
        }
        Rc::new(l)
    }
    /// The header of impl `im`: what it is for, and the trait. Each lifetime that is left out in it has a number.
    fn header_trees(&mut self, im: usize) -> Option<Rc<HeaderTrees>> {
        if let Some(x) = self.tl.known.header_trees.get(&im) {
            return x.clone();
        }
        // Its own types may be named in it: these are asked for by a second reader, which finds nothing here.
        self.tl.known.header_trees.insert(im, None);
        let module = self.g.impl_at(im).module;
        let r = self.read_in(module, |fx| fx.read_header(im)).flatten().map(Rc::new);
        self.tl.known.header_trees.insert(im, r.clone());
        r
    }
    fn read_header(&mut self, im: usize) -> Option<HeaderTrees> {
        let g = self.g;
        let x = g.impl_at(im);
        self.reset();
        self.module = x.module;
        let ti = (x.for_tok != 0).then(|| &g.timpls[x.id as usize]);
        self.enter_impl(x, ti.map(|t| t.tr), ti.map_or(0, |t| t.args));
        if let Some(t) = ti {
            self.kb = (t.b0, t.nb);
        }
        if x.gt != 0 {
            self.generics(x.gt, 0, false);
        }
        self.p = if x.for_tok != 0 { x.for_tok + 1 } else { x.ty_tok };
        let mut demands = vec![];
        let l = self.trees_of(false, |fx| {
            let me = fx.ty_unsized();
            fx.self_ty = me;
            if x.for_tok != 0 {
                (fx.p, fx.half, fx.halfo) = (x.ty_tok, false, false);
                fx.a_node(|fx| {
                    fx.trait_ref(me);
                    fx.trees.is(Of::Parts);
                    t::UNIT
                });
            }
            let nodes = fx.trees.nodes.len();
            fx.trees.demands = Some(vec![]);
            let list = x.lt.max(x.gt & !GC);
            fx.read_demands(&[list, g.find_where(x.for_tok.max(x.ty_tok))]);
            fx.trees.nodes.truncate(nodes);
            demands = fx.trees.demands.take()?;
            Some(())
        })?;
        let mut nodes = l.first()?.nodes.to_vec();
        let mut left_out = 0;
        for x in &mut nodes {
            if let Node::Life(life @ Life::LeftOut) | Node::Lasts(life @ Life::LeftOut) = x {
                *life = Life::Header(left_out);
                left_out += 1;
            }
        }
        let this = Tree { nodes: nodes.into(), from: 0 };
        let of_trait = ti.map(|_| this.next());
        let names = if x.lt == 0 { vec![] } else { own_lifes(g, x.lt) };
        let items = ti.map_or(vec![], |t| {
            let t = &g.traits[t.tr];
            let items = g.atys.slice(t.t0 as usize, t.nt as usize);
            items.iter().filter_map(|a| self.read_item_tree(im, a.name)).collect()
        });
        Some(HeaderTrees { this, of_trait, left_out, names, demands, items })
    }
    /// The bounds in the lists and behind the `where`s at `heads`.
    fn read_demands(&mut self, heads: &[u32]) {
        for q in heads.iter().filter(|q| **q != 0) {
            (self.half, self.halfo) = (false, false);
            if self.g.tok(*q) == kw(s::WHERE) {
                self.p = *q;
                self.where_bounds(&mut vec![]);
            } else {
                self.param_bounds(*q, &mut vec![], true);
            }
        }
    }
    fn read_item_tree(&mut self, im: usize, name: u32) -> Option<ItemTree> {
        let g = self.g;
        let list = self.item_type(im, name)?;
        let around = self.psc.len();
        let gat = self.gat;
        let mut names = vec![];
        let q = if g.tok(list) == k::EQ {
            list
        } else {
            g.generics(list, |name, at| {
                let t = t::PARAM0 + self.psc.len() as u32;
                let c = if g.tok(at - 1) == kw(s::CONST) {
                    self.cpar_ty(at)
                } else {
                    0
                };
                self.psc.push((name, t, c));
            });
            names = own_lifes(g, list);
            self.gat = list;
            g.skip_angles(list)
        };
        // Glued to what ends the list, as in `type Item<'a>=&'a u8;`.
        let starts = matches!(g.tok(q), k::EQ | k::GE | k::SHREQ);
        (self.p, self.half, self.halfo) = (q + 1, false, false);
        let (mut ty, mut hidden) = (t::UNIT, vec![]);
        let tree = starts
            .then(|| {
                self.trees_of(false, |fx| {
                    (fx.trees.gives, fx.trees.demands) = (true, Some(vec![]));
                    ty = fx.ty_unsized();
                    hidden = std::mem::take(&mut fx.trees.hidden);
                    Some(())
                })
            })
            .flatten();
        self.gat = gat;
        self.psc.truncate(around);
        // An `impl Trait` in it is none of this reader's.
        let x = g.impl_at(im);
        let ti = &g.timpls[x.id as usize];
        let it = di(g.names.get(TROWN | ti.tr.bits(), name).ty) as u32;
        let known = g.iitems[(ti.items + g.iitem(mkdef(d::ATYPE, it), ti.tr)) as usize];
        Some(ItemTree { name, ty: known.checked_sub(1).unwrap_or(ty), tree: tree?.pop()?, names, hidden })
    }
    fn region_of(&mut self, x: Life, scope: &Scope, w: &mut Laying) -> u32 {
        let mut at = Some(scope);
        // Those within `Fn(..)` and pointers to fns count for the result of these.
        let mut counts = true;
        let r = match x {
            Life::Static => {
                w.takes.push(STATIC);
                let mut around = scope.around;
                counts = !scope.binds.in_call();
                while let Some(s) = around {
                    counts &= !s.binds.in_call();
                    around = s.around;
                }
                STATIC
            }
            Life::LeftOut if scope.binds.by_type() => {
                w.takes.push(NONE);
                return if let Binds::Around(x) = scope.binds { x } else { BOUND };
            }
            Life::Header(_) if scope.binds.by_type() => return BOUND,
            Life::LeftOut if scope.binds == Binds::Demand => {
                if let Some(only) = w.bound_out {
                    return only.unwrap_or(UNKNOWN);
                }
                w.bound += 1;
                let r = BOUND + w.bound;
                w.bound_in.push(r);
                return r;
            }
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
                let Some(s) = at else {
                    w.takes.push(NONE);
                    if scope.binds != Binds::Demand {
                        return BOUND;
                    }
                    let known = w.bound_names.iter().find(|r| r.life == x).map(|r| r.is);
                    return known.unwrap_or_else(|| {
                        w.bound += 1;
                        w.bound_names.push(Region { life: x, is: BOUND + w.bound });
                        BOUND + w.bound
                    });
                };
                if let Some(r) = s.lifes.iter().find(|r| r.life == x) {
                    w.takes.push(if r.is < BOUND { r.is } else { NONE });
                    break r.is;
                }
                counts &= !s.binds.in_call();
                at = s.around;
            },
        };
        if w.result.is_none() && counts && scope.here && r < BOUND && !w.inputs.contains(&r) {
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
            // Only its defaults may name one.
            return if g.life_slots(t) == 0 {
                self.unknown(t, &mut out.l, &mut out.tys);
                Ok(())
            } else if mods(t) == 0 && !self.opened(t).open && self.opened(t).n == 0 {
                self.lay_parts(t, &[], &[], scope, STATIC, w, out)
            } else {
                eprintln!("BOTH while laying: nothing is written of `{}`", self.tn(t));
                Err("places without a word")
            };
        };
        let (lifes, types) = tree.parts();
        match of {
            Of::Same => match types.first() {
                Some(tree) => self.lay(t, tree, scope, object, w, out),
                None => Err("nothing in brackets"),
            },
            Of::Param(i) => {
                let Some((of, x)) = scope.with_given() else {
                    return Err("parameter");
                };
                match (x.trees.get(i as usize), x.defaults.get(i as usize)) {
                    (Some((tree, scope)), _) => self.lay(t, tree, scope, object, w, out),
                    (None, Some(Some((_, tree)))) => self.lay(t, tree, of, object, w, out),
                    // Itself what nobody wrote.
                    _ => self.lay(t, &Tree::nothing(), scope, object, w, out),
                }
            }
            Of::Parts => {
                let o = self.opened(t);
                if o.open {
                    eprintln!("BOTH while reading: `{}` is open: {:?}", self.tn(t), &tree.nodes[tree.from..]);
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
                let (mut within, own_type) = (STATIC, t);
                for x in lifes {
                    let r = self.region_of(x, scope, w);
                    out.l.push(r);
                    // Behind a reference an object lives as long as that.
                    if mods(t) != 0 {
                        within = r;
                    }
                }
                if types.len() > o.parts.len() {
                    eprintln!(
                        "BOTH while reading: `{}` has {} of {} parts: {:?}",
                        self.tn(t),
                        types.len(),
                        o.parts.len(),
                        &tree.nodes[tree.from..]
                    );
                    return Err("number of types");
                }
                let own: Vec<u32> = out.l[out.l.len() - o.n as usize..].to_vec();
                self.lay_parts(own_type, &own, &types, scope, within, w, out)
            }
            Of::Alias { it, args } => {
                let Some(alias) = self.alias_tree(it) else {
                    return Err("alias not read");
                };
                let given: Vec<u32> = lifes.iter().map(|x| self.region_of(*x, scope, w)).collect();
                let lifes = alias.names.iter().zip(given);
                let lifes = lifes.map(|(name, is)| Region { life: Life::Named(*name), is }).collect();
                let mut of: Vec<Ty> = g.tuple_of(args).iter().map(|t| self.type_in(*t, scope)).collect();
                for x in alias.defaults.iter().skip(of.len()) {
                    let (t, _) = x.as_ref().ok_or("parameter of an alias")?;
                    of.push(g.subst(*t, &of));
                }
                let given = Given {
                    trees: types.into_iter().map(|x| (x, scope)).collect(),
                    types: of,
                    defaults: alias.defaults.clone(),
                    is_alias: true,
                };
                let of = Scope { lifes, given: Some(given), around: None, binds: Binds::No, here: false };
                self.lay(t, &alias.tree, &of, STATIC, w, out)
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
                // `f: for<'a> fn(&'a u8) -> <T as Tr<'a>>::Out`: the type does not say which one it binds is in `Out`,
                // so those of a parameter have numbers.
                let numbered = std::mem::take(&mut w.whole_param);
                let is = |i: usize| if numbered { BOUND + 1 + i as u32 } else { BOUND };
                let names = lifes.iter().enumerate().map(|(i, x)| Region { life: *x, is: is(i) }).collect();
                let inner = Scope::within(scope, names, if numbered { Binds::Demand } else { Binds::Type });
                (w.bound, w.bound_in, w.bound_out) = (lifes.len() as u32, vec![], None);
                w.bound_names.clear();
                // Behind the result stand marks for the ABI.
                let l: Vec<Ty> = g.tuple_of(e).iter().copied().filter(|t| *t != t::CABI).collect();
                let takes = std::mem::take(&mut w.takes);
                for (i, (t, tree)) in l.iter().zip(&types).enumerate() {
                    if i + 1 < l.len() {
                        let from = out.l.len();
                        self.lay(*t, tree, &inner, STATIC, w, out)?;
                        if numbered {
                            w.takes_in(&out.l[from..]);
                        }
                    } else if numbered {
                        w.bound_out = Some(w.only_bound());
                        self.lay(*t, tree, &inner, STATIC, w, out)?;
                    } else {
                        let gives = inner.gives(&w.takes);
                        self.lay(*t, tree, &gives, STATIC, w, out)?;
                    }
                }
                (w.takes, w.bound_out) = (takes, None);
                Ok(())
            }
            Of::Item { it, args } => self.lay_item(t, (it, self.type_in(args, scope)), tree, scope, w, out),
            Of::Bind(_) => match types.last() {
                Some(tree) => self.lay(t, tree, scope, object, w, out),
                None => Err("no type behind a `=`"),
            },
            Of::Object => self.lay_object(t, tree, scope, object, w, out),
            // What it captures is asked for where the fn is called.
            Of::Hidden => {
                let from = out.l.len();
                self.unknown(t, &mut out.l, &mut out.tys);
                if let Some((alias, _)) = scope.with_given().filter(|x| x.1.is_alias) {
                    let is = self.captured(t, alias, w);
                    out.l[from..].iter_mut().filter(|x| **x == UNKNOWN).for_each(|x| *x = is);
                }
                Ok(())
            }
        }
    }
    /// The types in `t`, which has the lifetimes `own`: what the text says of them, `types`, and defaults.
    /// `within`: how long an object there lives.
    #[allow(clippy::too_many_arguments)]
    fn lay_parts(
        &mut self,
        t: Ty,
        own: &[u32],
        types: &[Tree],
        scope: &Scope,
        within: u32,
        w: &mut Laying,
        out: &mut Pat,
    ) -> Result<(), Gap> {
        let g = self.g;
        let parts = self.opened(t).parts;
        let adt = self.adt_of(t).filter(|_| mods(t) == 0);
        for (i, part) in parts.iter().enumerate() {
            if let Some(tree) = types.get(i) {
                let object = match adt.filter(|_| self.object_of(*part).is_some()) {
                    Some(_) => self.object_of_part(mkdef(d::TYPE, t), i as u32, own),
                    None => within,
                };
                self.lay(*part, tree, scope, object, w, out)?;
                continue;
            }
            if g.life_slots(*part) == 0 {
                self.unknown(*part, &mut out.l, &mut out.tys);
                continue;
            }
            let Some(adt) = adt else {
                self.lay(*part, &Tree::nothing(), scope, STATIC, w, out)?;
                continue;
            };
            let x = &g.adts[adt as usize];
            let defaults = self.defaults_of(x.gt, x.module);
            let names = if x.lt == 0 { vec![] } else { own_lifes(g, x.lt) };
            let lifes = names.into_iter().zip(own);
            let lifes = lifes.map(|(name, is)| Region { life: Life::Named(name), is: *is }).collect();
            let trees = types.iter().map(|x| (x.clone(), scope)).collect();
            let tree = defaults.get(i).cloned().flatten();
            // Said by nobody: a default in one of its own arguments.
            let Some((_, tree)) = tree else {
                self.lay(*part, &Tree::nothing(), scope, STATIC, w, out)?;
                continue;
            };
            let given = Given { trees, types: parts.iter().copied().collect(), defaults, is_alias: false };
            let of = Scope { given: Some(given), ..Scope::of(lifes) };
            self.lay(*part, &tree, &of, within, w, out)?;
        }
        Ok(())
    }
    /// The type `t` of a tree in terms of the item that is laid out.
    fn type_in(&self, t: Ty, scope: &Scope) -> Ty {
        match scope.with_given() {
            Some((_, x)) if self.g.hasp(t) => self.g.subst(t, &x.types),
            _ => t,
        }
    }
    /// Which lifetime the `impl Trait` `t` of the alias with this scope captures: the one that it says, or the only one
    /// that the alias has. Of several it is a new one, which each of these outlives.
    fn captured(&mut self, t: Ty, alias: &Scope, w: &mut Laying) -> u32 {
        let g = self.g;
        let Tk::Proj(it, _) = g.tys[(t & BASE) as usize] else {
            return UNKNOWN;
        };
        let start = g.atys[it as usize].tok;
        let said: Vec<Life> = (start + 1..impl_end(g, start).0)
            .filter(|q| g.tok(*q).kind() == k::LIFE && (*q == start + 1 || g.tok(*q - 1) == k::PLUS))
            .map(|q| Life::called(g.tok(q).payload()))
            .collect();
        match (&said[..], &alias.lifes[..]) {
            ([life], _) => self.region_of(*life, alias, w),
            ([], []) => STATIC,
            ([], [one]) => one.is,
            ([], several) => {
                w.n += 1;
                w.among.extend(several.iter().map(|r| (r.is, w.n)));
                w.n
            }
            _ => UNKNOWN,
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
        let (lifes, types) = tree.parts();
        let o = self.opened(t);
        let own = tree.lasts().map(|x| self.region_of(x, scope, w));
        let Some(tr) = self.object_of(t) else {
            // `dyn Send + 'a`
            out.l.push(own.unwrap_or(object));
            return Ok(());
        };
        let lives = self.trait_lives(tr, 0);
        let own = own.unwrap_or(match lives {
            0 => object,
            1 => STATIC,
            _ => match self.trait_region(tr, 0).and_then(|i| lifes.get(i as usize)) {
                // That is any lifetime at each use of the signature: it says nothing.
                Some(Life::Named(name)) if w.late.contains(name) => object,
                Some(x) => self.region_of(*x, scope, w),
                None => UNKNOWN,
            },
        });
        out.l.push(own);
        if o.n as usize != 1 + lifes.len() {
            return Err("lifetimes of an object");
        }
        // What the trait is given, and then its associated types by their numbers.
        let one = o.parts.first().copied().unwrap_or(t::UNIT);
        let mut parts = g.tuple_of(one).to_vec();
        let items = match g.tys[(t & BASE) as usize] {
            Tk::Dyn(d, ..) => g.shape(d).1.to_vec(),
            _ => return Err("object without a shape"),
        };
        let gives = parts.split_off(parts.len().checked_sub(items.len()).ok_or("items of an object")?);
        let bind = |x: &Tree| match x.node() {
            Some(Node::Type { of: Of::Bind(name), .. }) => Some(name),
            _ => None,
        };
        let calls = is_fn_trait(tr) && types.iter().all(|x| bind(x).is_none());
        let binds = if calls { Binds::Type } else { scope.binds };
        let inner = Scope::within(scope, vec![], binds);
        for x in lifes {
            let r = self.region_of(x, &inner, w);
            out.l.push(r);
        }
        let from = out.l.len();
        let mut given = types.iter().filter(|x| bind(x).is_none());
        let around = std::mem::take(&mut w.takes);
        if calls {
            let takes = parts.first().ok_or("object of a closure")?;
            parts = g.tuple_of(*takes).to_vec();
        }
        for t in parts {
            match given.next() {
                Some(tree) => self.lay(t, tree, &inner, STATIC, w, out)?,
                None => self.unknown(t, &mut out.l, &mut out.tys),
            }
        }
        for (it, t) in items.iter().zip(gives) {
            let named = types.iter().find(|x| bind(x) == Some(g.atys[*it as usize].name));
            match if calls { given.next() } else { named } {
                Some(tree) if calls => {
                    let gives = inner.gives(&w.takes);
                    self.lay(t, tree, &gives, STATIC, w, out)?
                }
                Some(tree) => self.lay(t, tree, &inner, STATIC, w, out)?,
                None => self.unknown(t, &mut out.l, &mut out.tys),
            }
        }
        w.takes = around;
        if calls && types.is_empty() {
            // `dyn Call` of `trait Call = Fn(&u8) -> u8`
            out.l[from..].iter_mut().filter(|x| **x == UNKNOWN).for_each(|x| *x = BOUND);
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
        let written = t;
        // The impl around it may say itself what it is.
        let t = match self.item_of_impl(it, args) {
            // One with lifetimes of its own stays what it is in the type, too.
            Some(is) if g.own_life_count(it) == 0 => is,
            _ if t & LOCAL == 0 && g.hasj(t) => self.nz(t),
            _ => t,
        };
        self.is_item(written, t);
        let x = &g.atys[it as usize];
        let tr = g.trait_of(it);
        let (args, more) = if x.np == 0 {
            (args, vec![])
        } else {
            let l = g.tuple_of(args);
            (l[0], g.tuple_of(l[1]).to_vec())
        };
        // Of those of the impl itself in its arguments it says what they are.
        self.assume_own();
        let of: Vec<Ty> = g.trargs(tr, &args).iter().map(|t| self.own_items(*t)).collect();
        let (lifes, trees) = tree.parts();
        // Its own come last.
        let own = lifes
            .len()
            .checked_sub(g.own_life_count(it) as usize)
            .ok_or("own lifetimes of an item")?;
        let own_types = trees.len().checked_sub(more.len()).ok_or("own types of an item")?;
        let mut regions: Vec<u32> = lifes.iter().map(|x| self.region_of(*x, scope, w)).collect();
        let lent = regions.split_off(own);
        // `Self::Item` in an impl of that trait, or of one below it: what the header gives it. So in a trait.
        let given = w.of.clone().filter(|_| own_types == 0 && own == 0 && of[0] == w.me);
        let given = given.and_then(|a| if a.tr == tr { Some(a) } else { self.above(&a, tr, 0) });
        if let Some(a) = &given {
            regions.clone_from(&a.lifes);
        }
        regions.resize(g.trait_life_count(it) as usize, UNKNOWN);
        let mut pats: Vec<Vec<u32>> = vec![];
        for (i, t) in of.iter().enumerate() {
            let from = out.l.len();
            let said = given.as_ref().and_then(|a| a.args.get(i.checked_sub(1)?));
            match (trees[..own_types].get(i), said) {
                (Some(tree), _) => {
                    let object = match i.checked_sub(1).filter(|_| self.object_of(*t).is_some()) {
                        Some(i) => self.object_of_part(mkdef(d::TRAIT, tr.bits()), i as u32, &regions),
                        None => STATIC,
                    };
                    self.lay(*t, tree, scope, object, w, out)?
                }
                (None, Some(p)) => out.add(p),
                // `Self::Item` in an impl.
                _ if i == 0 && w.this.is_some() && *t == w.me => {
                    let (header, lifes) = w.this.clone().ok_or("no impl")?;
                    self.lay(*t, &header.this, &Scope::of(lifes), STATIC, w, out)?;
                }
                _ if i > 0 && own_types > 0 && self.lay_default(tr, i - 1, (&of[..i], &regions, &pats), out) => {}
                _ => self.unknown(*t, &mut out.l, &mut out.tys),
            }
            pats.push(out.l.split_off(from));
        }
        if let Some((header, lifes)) = w.this.clone().filter(|_| more.is_empty() && lent.is_empty()) {
            if let Some(item) = self.item_of_own(&header, w.im, it, &of) {
                let item = &header.items[item];
                let t = self.nz_or(item.ty);
                self.is_item(written, t);
                return self.lay(t, &item.tree, &Scope::of(lifes), STATIC, w, out);
            }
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
            let within: Vec<u32> = pats.iter().chain(lists.iter().map(|x| &x.1)).flatten().copied().collect();
            // Where a bound has to say it, see `fill_by_bounds`, nothing is said.
            let known = !regions.contains(&UNKNOWN) && !within.contains(&UNKNOWN);
            if known && (!regions.is_empty() || within.iter().any(is_region)) {
                let args = pats.into_iter().chain(lists.into_iter().map(|x| x.1));
                let args = args.map(|l| alone(l, &out.tys, &out.of)).collect();
                say_of(&mut out.of, lifetimes::Of { ty: t, lifes: regions, args });
            }
            return Ok(());
        }
        let l = self.with_lists(out, |fx| fx.by_impl(it, &of, &regions, pats, &lent, lists, 0));
        let Some(l) = l else {
            // `type Item = U` with an `F: Fn() -> U`: only the bound says what that is, and it has no lifetimes.
            let t = self.known_here(t);
            if g.life_slots(t) == 0 {
                self.unknown(t, &mut out.l, &mut out.tys);
                return Ok(());
            }
            let types: Vec<String> = of.iter().map(|t| self.tn(*t)).collect();
            let (item, types, t) = (g.name(x.name), types.join(", "), self.tn(t));
            eprintln!("BOTH while laying: no impl gives {item} of {types} for `{t}`");
            return Err("item that no impl gives");
        };
        out.l.extend(l);
        Ok(())
    }
    /// The type `t` of the signature is `is` here, though it is still written as a projection.
    fn is_item(&mut self, t: Ty, is: Ty) {
        let t = if t & LOCAL == 0 && self.g.hasj(t) {
            self.nz_or(t)
        } else {
            t
        };
        let c = self.slo.rec.as_mut().unwrap();
        if t != is && t & LOCAL == 0 && item_of(self.g, t) && c.items.iter().all(|x| x.0 != t) {
            c.items.push((t, is));
        }
    }
    /// Which item of the impl `im` around it, with this header, says what `it` is for these types, if that impl does:
    /// for its own parameters.
    fn item_of_own(&mut self, header: &HeaderTrees, im: Option<usize>, it: u32, of: &[Ty]) -> Option<usize> {
        let g = self.g;
        let (tr, x) = (g.trait_of(it), g.impl_at(im?));
        if x.for_tok == 0 || g.timpls[x.id as usize].tr != tr {
            return None;
        }
        // Often its bounds alone say what some of its parameters are, so nothing is chosen here.
        if *g.trargs(tr, &g.timpls[x.id as usize].args) != *of {
            return None;
        }
        header.items.iter().position(|y| y.name == g.atys[it as usize].name)
    }
    /// The lifetimes in the parameters and the result of fn `f`, from their trees.
    fn laid_sig(&mut self, f: FnId) -> Result<Laid, Gap> {
        let g = self.g;
        let fun = &g.fns[f];
        let trees = self.sig_trees(f).ok_or("signature not read")?;
        let im = (fun.imp as usize).checked_sub(1);
        let mut w = Laying::new(im, fun.self_ty);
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
        w.number(names.into_iter().map(Life::Named), &mut lifes);
        // Of them those that nothing is asked of.
        w.late = self.late_names(mine & !GC, g.find_where(fun.sig + g.tok(fun.sig).payload() + 1));
        let mut said = Said::default();
        if let Some(im) = im {
            let header = self.header_trees(im).ok_or("header not read")?;
            let mut own = lifes.clone();
            w.number((0..header.left_out).map(Life::Header), &mut own);
            w.this = Some((header.clone(), own.clone()));
            self.lay_header(im, &mut w)?;
            said = self.lay_demands(&header.demands, &Scope::of(own), &mut w)?;
        } else if let Some(tr) = fun.of_trait() {
            let names = lifes.iter().filter_map(|r| match r.life {
                Life::Named(name) => Some((name, r.is)),
                _ => None,
            });
            let names = Sig { names: names.collect(), ..Default::default() };
            w.of = Some(self.own_trait(tr, &names));
        }
        let scope = Scope { here: true, ..Scope::of(lifes) };
        // What a `T::Item` leaves out other bounds say.
        said.add(self.lay_demands(&trees.demands, &scope, &mut w)?);
        w.inputs.clear();
        if fun.of_trait().is_some() {
            said.asks.extend(w.of.clone());
        }
        let types = g.tylist.slice(fun.params as usize, fun.nparams as usize).to_vec();
        let (mut params, mut of_receiver) = (vec![], 0);
        for (t, tree) in types.iter().zip(&trees.params) {
            let mut p = Pat::default();
            w.whole_param = matches!(tree.node(), Some(Node::Type { of: Of::Pointer, .. }));
            self.lay(*t, tree, &scope, STATIC, &mut w, &mut p)?;
            params.push(p);
            if params.len() == 1 {
                of_receiver = w.inputs.len();
            }
        }
        if params.len() != types.len() {
            return Err("number of parameters");
        }
        // Of `&self` the result has its lifetime, of a `self` with a type that of the only reference to `Self` in it;
        // else the only one there is.
        // Under the name of an alias it does not count as `Self`, and where none leads to it only the others count.
        let mut of_self = vec![];
        if let (true, Some(p), Some(tree)) = (fun.has_self, params.first(), trees.params.first()) {
            if tree.names(|of| of == Of::This) || !tree.names(|of| matches!(of, Of::Alias { .. })) {
                self.refs_to_self(types[0], &p.l, fun.self_ty, &mut of_self);
            }
            if of_self.is_empty() {
                w.inputs.drain(..of_receiver);
            }
        }
        w.result = Some(if let [x] = of_self[..] {
            Some(x)
        } else if let [x] = w.inputs[..] {
            Some(x)
        } else {
            None
        });
        let mut ret = Pat::default();
        let mut out = None;
        match &trees.ret {
            Some(tree) if !fun.asyn => self.lay(fun.ret, tree, &scope, STATIC, &mut w, &mut ret)?,
            _ => self.unknown(fun.ret, &mut ret.l, &mut ret.tys),
        }
        if fun.asyn {
            let mut p = Pat::default();
            let future = g.tys[(fun.ret & BASE) as usize];
            let gives = match future {
                Tk::Proj(it, a) => {
                    let args = g.hidden_args(it, a);
                    g.item_types(it).next().map(|x| self.nz_or(g.subst(x.1, &args)))
                }
                _ => None,
            };
            if let Some(tree) = &trees.ret {
                self.lay(gives.ok_or("future without a type")?, tree, &scope, STATIC, &mut w, &mut p)?;
            }
            out = Some(p);
        }
        let mut hides = self.lay_hides(&trees.hidden, &scope, &mut w)?;
        if let (None, Some((header, lifes)), true) = (&hides, w.this.clone(), g.opaque_result(fun.ret)) {
            // `-> Self::Out` with a `type Out = impl Tr`
            for item in &header.items {
                if self.nz_or(item.ty) != fun.ret {
                    continue;
                }
                hides = self.lay_hides(&item.hidden, &Scope::of(lifes.clone()), &mut w)?;
            }
        }
        if let Some(h) = &mut hides {
            h.all |= !fun.home.is_own() && !h.uses;
        }
        let known = self.fill_said(&mut said);
        for p in params.iter_mut().chain([&mut ret]) {
            self.fill_by_bounds(p, &known);
        }
        said.outlives.append(&mut w.among);
        let names = scope.lifes.iter().filter_map(|r| match r.life {
            Life::Named(name) => Some((name, r.is)),
            _ => None,
        });
        let left_out = w.result.flatten().filter(|_| trees.ret.is_some()).map(|x| {
            if x == STATIC {
                Input::Static
            } else {
                Input::Own(x - 1)
            }
        });
        let mut me = None;
        if let Some((header, lifes)) = w.this.clone() {
            let mut p = Pat::default();
            self.lay(fun.self_ty, &header.this, &Scope::of(lifes), STATIC, &mut w, &mut p)?;
            self.fill_by_bounds(&mut p, &known);
            me = Some(p);
        }
        let mut of_impl = w.of.filter(|_| im.is_some());
        for p in of_impl.iter_mut().flat_map(|a| &mut a.args) {
            self.fill_by_bounds(p, &known);
        }
        Ok(Laid {
            n: w.n + 1,
            left_out,
            me,
            of_impl,
            out,
            hides,
            names: names.collect(),
            params,
            ret,
            said,
        })
    }
    /// `known_sig` from trees.
    fn sig_by_trees(&mut self, f: FnId) -> Result<Sig, Gap> {
        let g = self.g;
        let fun = &g.fns[f];
        self.enter_fn(fun);
        self.assume_fn(fun);
        let im = (fun.imp as usize).checked_sub(1);
        // Which of its own types the impl says itself is noted there.
        self.start_record(&[], im);
        let x = self.laid_sig(f)?;
        let b = &mut self.slo.binders[0];
        (b.names, b.n) = (x.names.iter().map(|n| (n.0, n.1 - 1)).collect(), x.n - 1);
        let (asks, whole) = x.said.asks.into_iter().partition(|a| a.own.is_empty());
        let mut r = Sig {
            left_out: x.left_out,
            params: x.params,
            ret: x.ret,
            me: x.me,
            of_impl: x.of_impl,
            n: x.n,
            names: x.names,
            late: vec![],
            outlives: x.said.outlives,
            types: x.said.types,
            asks,
            whole,
            out: x.out,
            hides: x.hides,
            of: x.said.of,
            lasting: x.said.lasting,
        };
        self.by_traits(fun, &mut r.types);
        // Of what the impl is for holds what its type asks, and of what its trait is given.
        if let Some(p) = &r.me {
            self.implied(fun.self_ty, &p.l, &p.tys, &mut r.outlives, &mut r.types);
        }
        for (t, p) in r.of_impl.iter().flat_map(|a| a.types.iter().zip(&a.args)) {
            self.implied(*t, &p.l, &p.tys, &mut r.outlives, &mut r.types);
        }
        let mine = if fun.gt != 0 { fun.gt } else { own_list(g, fun.sig) };
        let wh = g.find_where(fun.sig + g.tok(fun.sig).payload() + 1);
        Ok(self.finish_sig(fun, r, mine & !GC, wh))
    }
    /// What the bounds of each `impl Trait` in the result say of lifetimes.
    fn lay_hides(&mut self, l: &[Hidden], scope: &Scope, w: &mut Laying) -> Result<Option<Hides>, Gap> {
        let g = self.g;
        let mut r: Option<Hides> = None;
        for x in l {
            let all = x.uses.is_none() && g.edition_of(x.start) >= "2024";
            let mut h = Hides { all, uses: x.uses.is_some(), ..Default::default() };
            let own = |x: &u32| *x != STATIC && *x < BOUND;
            for demand in &x.demands {
                match demand {
                    Demand::Lasts { whose, life } => {
                        let r = self.region_of(*life, scope, w);
                        // Not that of one within its bounds.
                        h.outlives.extend((whose.ty != lifetimes::WITHIN).then_some(r));
                        h.may.extend(Some(r).filter(own));
                    }
                    Demand::Is(is) => {
                        let (ask, _) = self.lay_is(is, scope, w)?;
                        let Some(ask) = ask else { continue };
                        if ask.lifes.iter().any(|x| is_bound(*x)) && self.trait_lives(ask.tr, 0) == 2 {
                            // `for<'a> Tr<'a>` with a `trait Tr<'a>: 'a` outlives all.
                            h.outlives = vec![STATIC];
                        }
                        let pats = ask.args.iter().chain(ask.items.iter().map(|x| &x.1));
                        let named = ask.lifes.iter().copied().chain(pats.flat_map(regions_in));
                        h.may.extend(named.filter(own));
                    }
                    Demand::Outlives { .. } => {}
                }
            }
            if let Some(uses) = &x.uses {
                h.may = uses.iter().map(|x| self.region_of(*x, scope, w)).collect();
            }
            // With several it is not known which hides what.
            if let Some(before) = &r {
                h.all |= before.all;
                h.uses &= before.uses;
                h.may.extend(&before.may);
                h.outlives.clear();
            }
            r = Some(h);
        }
        Ok(r)
    }
    /// What the demands leave out of a `T::Item` others among them say. Gives those about parameters.
    fn fill_said(&mut self, said: &mut Said) -> Vec<Ask> {
        let asks = std::mem::take(&mut said.asks);
        let (mut whole, mut asks): (Vec<Ask>, Vec<Ask>) = asks.into_iter().partition(|a| !a.own.is_empty());
        let known = asks.clone();
        self.fill_whole(&mut whole, &known);
        for a in asks.iter_mut().chain(&mut whole) {
            for p in a.args.iter_mut().chain(a.items.iter_mut().map(|x| &mut x.1)) {
                self.fill_by_bounds(p, &known);
            }
        }
        asks.extend(whole);
        said.asks = asks;
        known
    }
    /// What the header of impl `im` gives its trait, as a demand of what it is for. `w` has its trees.
    fn lay_header(&mut self, im: usize, w: &mut Laying) -> Result<(), Gap> {
        let g = self.g;
        let x = g.impl_at(im);
        let Some((header, lifes)) = w.this.clone() else {
            return Err("no header");
        };
        let Some(tree) = &header.of_trait else {
            return Ok(());
        };
        let ti = &g.timpls[x.id as usize];
        let types = g.trargs(ti.tr, &ti.args).to_vec();
        let scope = Scope::of(lifes);
        let mut a = Ask::plain(types[0], ti.tr);
        let (lifes, trees) = tree.parts();
        a.lifes = lifes.iter().map(|x| self.region_of(*x, &scope, w)).collect();
        a.types = types[1..].to_vec();
        let mut me = Pat::default();
        self.lay(types[0], &header.this, &scope, STATIC, w, &mut me)?;
        for (i, t) in types[1..].iter().enumerate() {
            let mut p = Pat::default();
            if let Some(tree) = trees.get(i) {
                let object = self.object_of_part(mkdef(d::TRAIT, ti.tr.bits()), i as u32, &a.lifes);
                self.lay(*t, tree, &scope, object, w, &mut p)?;
            } else {
                let lists: Vec<Vec<u32>> = [&me].into_iter().chain(&a.args).map(|p| p.l.clone()).collect();
                let given = (&types[..=i], &a.lifes[..], &lists[..]);
                if !self.lay_default(ti.tr, i, given, &mut p) {
                    self.unknown(*t, &mut p.l, &mut p.tys);
                }
            }
            a.args.push(p);
        }
        w.of = Some(a);
        w.inputs.clear();
        // What it says of its own types holds from the beginning.
        for item in &header.items {
            let it = di(g.names.get(TROWN | ti.tr.bits(), item.name).ty) as u32;
            if g.atys[it as usize].np == 0 && g.own_life_count(it) == 0 {
                let (of, is) = (g.intern(Tk::Proj(it, ti.args)), self.nz_or(item.ty));
                self.is_item(of, is);
            }
        }
        Ok(())
    }
    /// The default of parameter `i` of trait `tr`, which has these types, lifetimes and lists of the types so far.
    fn lay_default(
        &mut self,
        tr: TraitId,
        i: usize,
        (types, lifes, lists): (&[Ty], &[u32], &[Vec<u32>]),
        out: &mut Pat,
    ) -> bool {
        let Some(p) = self.known_default_of_trait(tr, i as u32) else {
            return false;
        };
        let parts: Vec<Option<Vec<u32>>> = lists.iter().cloned().map(Some).collect();
        let l = self.with_lists(out, |fx| fx.put_types(&p, lifes, &parts, types, 0));
        l.is_some_and(|l| {
            out.l.extend(l);
            true
        })
    }
    /// What `f` finds out about types that are in no tree, with the open types of `out`.
    fn with_lists<R>(&mut self, out: &mut Pat, f: impl FnOnce(&mut Self) -> R) -> R {
        self.with_types(out, f)
    }
    /// The header of trait impl `im` and what it asks for.
    fn laid_needs(&mut self, im: u32, i: usize) -> Result<Needs, Gap> {
        let g = self.g;
        let header = self.header_trees(i).ok_or("header not read")?;
        let ti = &g.timpls[im as usize];
        self.start_record(&[], Some(i));
        let mut w = Laying::new(Some(i), g.trargs(ti.tr, &ti.args)[0]);
        let mut lifes = vec![];
        w.number(header.names.iter().map(|n| Life::Named(*n)), &mut lifes);
        w.number((0..header.left_out).map(Life::Header), &mut lifes);
        w.this = Some((header.clone(), lifes.clone()));
        self.lay_header(i, &mut w)?;
        let mut said = self.lay_demands(&header.demands, &Scope::of(lifes.clone()), &mut w)?;
        let known = self.fill_said(&mut said);
        let of = w.of.clone().ok_or("no trait")?;
        let mut r = Needs::default();
        let mut me = Pat::default();
        self.lay(of.who, &header.this, &Scope::of(lifes.clone()), STATIC, &mut w, &mut me)?;
        (r.head.lifes, r.head.args) = (of.lifes, of.args);
        r.head.args.insert(0, me);
        // `impl<'a, T: Tr<'a>> From<X<'a, T>> for [T::Item; 4]`
        r.head.args.iter_mut().for_each(|p| self.fill_by_bounds(p, &known));
        for item in &header.items {
            let mut scope = Scope::of(lifes.clone());
            let own = item.names.iter().zip(1..);
            scope
                .lifes
                .extend(own.map(|(n, i)| Region { life: Life::Named(*n), is: BOUND + i }));
            let mut p = Pat::default();
            self.lay(item.ty, &item.tree, &scope, STATIC, &mut w, &mut p)?;
            self.fill_by_bounds(&mut p, &known);
            r.head.items.push((item.name, p));
        }
        r.head.n = w.n + 1;
        (r.asks, r.whole) = said.asks.into_iter().partition(|a| a.own.is_empty());
        (r.outlives, r.types) = (said.outlives, said.types);
        Ok(r)
    }
    /// What the demands `l` say.
    fn lay_demands(&mut self, l: &[Demand], scope: &Scope, w: &mut Laying) -> Result<Said, Gap> {
        let mut r = Said::default();
        for x in l {
            match x {
                Demand::Outlives { long, short } => r
                    .outlives
                    .push((self.region_of(*long, scope, w), self.region_of(*short, scope, w))),
                Demand::Lasts { whose, life } => {
                    let (p, names) = self.lay_whose(whose, scope, w)?;
                    let bound = names.iter().any(|r| r.life == *life);
                    if bound && regions_in(&p).iter().any(|x| is_bound(*x)) {
                        // `for<'b> <T as Tr<'b>>::Item: 'b` is not kept, as before.
                        continue;
                    }
                    // `for<'b> T: 'b`: for ever.
                    let to = if bound { STATIC } else { self.region_of(*life, scope, w) };
                    r.of.extend_from_slice(&p.of);
                    let own: Vec<u32> = regions_in(&p);
                    if item_of(self.g, whose.ty) {
                        if !own.is_empty() {
                            r.lasting.push((whose.ty, own, to));
                        }
                        self.params_live(whose.ty, to, &mut r.types);
                    } else if whose.names.is_empty() {
                        r.outlives
                            .extend(own.iter().filter(|x| **x != STATIC && **x < BOUND).map(|x| (*x, to)));
                        self.held_by(whose.ty, &mut |t| r.types.push((t, to)));
                    }
                    r.types.push((self.nz_or(whose.ty), to));
                }
                Demand::Is(is) => {
                    let (ask, of) = self.lay_is(is, scope, w)?;
                    if self.trait_lives(is.tr, 0) == 1 && is.whose.names.is_empty() && !item_of(self.g, is.whose.ty) {
                        let (p, _) = self.lay_whose(&is.whose, scope, w)?;
                        let own = regions_in(&p).into_iter().filter(|x| *x != STATIC && *x < BOUND);
                        r.outlives.extend(own.map(|x| (x, STATIC)));
                    }
                    r.asks.extend(ask);
                    r.of.extend(of);
                }
            }
        }
        Ok(r)
    }
    /// The lifetimes of the type that a demand is about, and those that the names of its `for<..>` stand for.
    fn lay_whose(&mut self, x: &Whose, scope: &Scope, w: &mut Laying) -> Result<(Pat, Vec<Region>), Gap> {
        (w.bound, w.bound_in, w.bound_out) = (x.names.len() as u32, vec![], None);
        w.bound_names.clear();
        let names = x.names.iter().zip(1..);
        let lifes: Vec<Region> = names.map(|(n, i)| Region { life: Life::Named(*n), is: BOUND + i }).collect();
        let mut p = Pat::default();
        if let Some(tree) = &x.tree {
            let inner = Scope::within(scope, lifes.clone(), scope.binds);
            self.lay(x.ty, tree, &inner, STATIC, w, &mut p)?;
        }
        Ok((p, lifes))
    }
    /// `T: Tr<'a, X, Item = Y>`; None if that says nothing of lifetimes.
    /// With what it says of the projections in its type.
    fn lay_is(&mut self, x: &Is, scope: &Scope, w: &mut Laying) -> Result<(Option<Ask>, Vec<lifetimes::Of>), Gap> {
        let g = self.g;
        let (who, names) = self.lay_whose(&x.whose, scope, w)?;
        let own = regions_in(&who);
        let of = who.of.clone();
        let (lifes, trees) = x.tree.parts();
        let mut r = Ask::plain(x.whose.ty, x.tr);
        // `<Ph<&'a T> as Tr>::Item` may be read as what it is; else what is said of it is kept.
        if self.life_slots(r.who) == 0 {
            r.who = self.nz_or(r.who);
        }
        if self.life_slots(r.who) != 0 {
            r.own = own;
        } else {
            r.said = Some(who).filter(|_| !own.is_empty());
        }
        let inner = |binds| Scope::within(scope, names.clone(), binds);
        let types = g.trargs(x.tr, &x.args)[1..].to_vec();
        if x.calls {
            let takes = g.tuple_of(*types.first().ok_or("a call that takes nothing")?).to_vec();
            let gives = x.items.first().map(|x| x.1);
            let inner = inner(Binds::Demand);
            for (i, t) in takes.iter().chain(&gives).enumerate() {
                let mut p = Pat::default();
                if i == takes.len() {
                    // All that its parameters name counts.
                    r.args.iter().for_each(|p: &Pat| w.takes_in(&p.l));
                    w.bound_out = Some(w.only_bound());
                }
                match trees.get(i) {
                    Some(tree) => self.lay(*t, tree, &inner, STATIC, w, &mut p)?,
                    None if *t == t::UNIT => continue,
                    None => return Err("types of a call"),
                }
                if i == takes.len() {
                    r.items.push((s::OUTPUT, p));
                } else {
                    r.args.push(p);
                }
                r.sugar.push(*t);
            }
            return Ok((Some(r), of));
        }
        let inner = inner(scope.binds);
        if trees.is_empty() && r.own.is_empty() && r.said.is_none() && lifes.is_empty() {
            return Ok((None, of));
        }
        r.lifes = lifes.iter().map(|x| self.region_of(*x, &inner, w)).collect();
        let bind = |x: &Tree| match x.node() {
            Some(Node::Type { of: Of::Bind(name), .. }) => Some(name),
            _ => None,
        };
        let mut given = trees.iter().filter(|x| bind(x).is_none());
        r.types.clone_from(&types);
        for t in &types {
            let mut p = Pat::default();
            match given.next() {
                Some(tree) => {
                    let object = if self.object_of(*t).is_some() {
                        self.object_of_part(mkdef(d::TRAIT, x.tr.bits()), r.args.len() as u32, &r.lifes)
                    } else {
                        STATIC
                    };
                    self.lay(*t, tree, &inner, object, w, &mut p)?
                }
                None => {
                    self.unknown(*t, &mut p.l, &mut p.tys);
                    let i = r.args.len() as u32;
                    if let Some(is) = Some(())
                        .filter(|_| p.l.contains(&UNKNOWN))
                        .and_then(|_| self.default_of_ask(i, &r))
                    {
                        p = is;
                    }
                }
            }
            r.args.push(p);
        }
        let mut items = x.items.iter();
        for tree in &trees {
            let (Some(name), (own, types)) = (bind(tree), tree.parts()) else {
                continue;
            };
            // `Item: Tr` is a demand of its own.
            let Some((_, t)) = items.as_slice().first().filter(|x| g.atys[x.0 as usize].name == name) else {
                continue;
            };
            items.next();
            let own: Vec<u32> = own.into_iter().map(|x| self.region_of(x, &inner, w)).collect();
            let mut p = Pat::default();
            self.lay(*t, types.last().ok_or("no type behind a `=`")?, &inner, STATIC, w, &mut p)?;
            if !own.is_empty() {
                for x in p.l.iter_mut().filter(|x| is_bound(**x) && **x != BOUND) {
                    *x = own.iter().position(|y| y == x).map_or(BOUND, |i| BOUND + 1 + i as u32);
                }
                if own.iter().any(|x| *x < BOUND) {
                    r.of_items.push((name, own));
                }
            }
            r.items.push((name, p));
        }
        Ok((Some(r), of))
    }
    #[inline]
    pub(super) fn reads_trees(&self) -> bool {
        self.tl.known.by_trees || said::Reading::now() == said::Reading::Trees
    }
    /// `known_sig` for the checker, from trees.
    pub(super) fn known_by_trees(&mut self, f: FnId) -> Option<Rc<Sig>> {
        let r = self.read_in(self.g.fns[f].module, |fx| fx.sig_by_trees(f))?;
        r.map_err(|gap| self.not_laid(gap)).ok().map(Rc::new)
    }
    /// What could not be laid out is told if the checker cannot decide without it.
    fn not_laid(&mut self, gap: Gap) {
        self.tl.known.unread.push((std::panic::Location::caller(), gap.to_string()));
    }
    /// `read_in`, where what is known of impls comes from trees.
    fn by_trees<R>(&mut self, m: u32, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        if self.reads_trees() {
            return self.read_in(m, f);
        }
        // What one reading has kept is of no use to the other: the numbers of the lifetimes may differ.
        let mut own = self.tl.known.others.take().unwrap_or_default();
        own.by_trees = true;
        let olds = std::mem::replace(&mut self.tl.known, *own);
        let r = self.read_in(m, f);
        let own = std::mem::replace(&mut self.tl.known, olds);
        self.tl.known.others = Some(Box::new(own));
        r
    }
    /// `known_needs` from trees.
    pub(super) fn needs_by_trees(&mut self, im: u32) -> Option<Rc<Needs>> {
        if let Some(x) = self.tl.known.laid.get(&im) {
            return x.clone();
        }
        // One that is being laid out needs nothing of itself.
        self.tl.known.laid.insert(im, None);
        let r = match self.impl_of_trait(im) {
            Some(i) => match self.laid_needs_there(im, i) {
                Ok(x) => Some(x),
                Err(gap) => {
                    eprintln!("BOTH head gap {gap}: {}", self.name_of_impl(im));
                    None
                }
            },
            None => Some(Needs { head: self.head_of(im), ..Default::default() }),
        };
        let r = r.map(Rc::new);
        self.tl.known.laid.insert(im, r.clone());
        r
    }
    /// `laid_needs` where impl number `i` is.
    fn laid_needs_there(&mut self, im: u32, i: usize) -> Result<Needs, String> {
        let g = self.g;
        let x = g.impl_at(i);
        let laid = self.by_trees(x.module, |fx| {
            let ti = &g.timpls[im as usize];
            fx.reset();
            (fx.module, fx.self_ty) = (x.module, g.trargs(ti.tr, &ti.args)[0]);
            fx.enter_impl(x, Some(ti.tr), ti.args);
            fx.kb = (ti.b0, ti.nb);
            if x.gt != 0 {
                fx.generics(x.gt, 0, false);
            }
            fx.laid_needs(im, i)
        });
        laid.unwrap_or(Err("not laid out")).map_err(str::to_string)
    }
    fn ask_in_words(&self, a: &Ask) -> String {
        let g = self.g;
        let types: Vec<String> = a.types.iter().chain(&a.sugar).map(|t| self.tn(*t)).collect();
        format!("{}: {}<{}>", self.tn(a.who), g.name(g.traits[a.tr].name), types.join(", "))
    }
    fn name_of_impl(&self, im: u32) -> String {
        let (g, ti) = (self.g, &self.g.timpls[im as usize]);
        format!("{} for {}", g.name(g.traits[ti.tr].name), self.tn(g.trargs(ti.tr, &ti.args)[0]))
    }
    #[cold]
    pub(super) fn compare_head(&mut self, im: u32, i: usize, old: &Head) {
        let name = self.name_of_impl(im);
        match self.laid_needs_there(im, i) {
            Err(gap) => eprintln!("BOTH head gap {gap}: {name}"),
            Ok(new) => {
                Same::default().head(&name, &new.head, old);
            }
        }
    }
    #[cold]
    pub(super) fn compare_needs(&mut self, im: u32, i: usize, old: &Needs) {
        let name = self.name_of_impl(im);
        let new = match self.laid_needs_there(im, i) {
            Ok(new) => new,
            Err(gap) => return eprintln!("BOTH head gap {gap}: {name}"),
        };
        // Where the heads differ the bounds are still compared, with the numbers that are the same.
        let mut same = Same::default();
        same.head(&name, &new.head, &old.head);
        let olds: Vec<&Ask> = old.asks.iter().chain(&old.whole).collect();
        same.asks(&name, new.asks.iter().chain(&new.whole).collect(), &olds, |a| self.ask_in_words(a));
        let all: Vec<u32> = (0..old.head.n).collect();
        self.compare_lives(&name, &same, (&new.outlives, &old.outlives), (&new.types, &old.types), &all);
    }
    fn compare_lives(
        &self,
        name: &str,
        same: &Same,
        (new, old): (&[(u32, u32)], &[(u32, u32)]),
        (new_types, old_types): (&[(Ty, u32)], &[(Ty, u32)]),
        there_is: &[u32],
    ) {
        for (a, b) in new {
            let (x, y) = (same.old(*a), same.old(*b));
            if *a != STATIC && x != y && !old.contains(&(x, y)) {
                eprintln!("BOTH outlives more: {name}: {x}: {y}");
            }
        }
        for (x, y) in old {
            let there = |p: &(u32, u32)| (same.old(p.0), same.old(p.1)) == (*x, *y);
            let known = |x: u32| x == STATIC || x >= BOUND || there_is.contains(&x);
            if *x != STATIC && x != y && known(*x) && known(*y & !PERHAPS) && !new.iter().any(there) {
                eprintln!("BOTH outlives less: {name}: {x}: {y}");
            }
        }
        for (t, b) in new_types {
            let y = same.old(*b);
            if !old_types.contains(&(*t, y)) {
                eprintln!("BOTH lasts more: {name}: {}: {y}", self.tn(*t));
            }
        }
        // The old reading numbers what the header leaves out twice: the second one is nowhere else.
        for (t, y) in old_types
            .iter()
            .filter(|x| x.0 != NONE && (x.1 & !PERHAPS == 0 || x.1 >= BOUND || there_is.contains(&(x.1 & !PERHAPS))))
        {
            if !new_types.iter().any(|p| (p.0, same.old(p.1)) == (*t, *y)) {
                eprintln!("BOTH lasts less: {name}: {}: {y}", self.tn(*t));
            }
        }
    }
    /// Is the signature of fn `f` that was read by its text, `old`, the same as the one from its trees?
    #[cold]
    pub(super) fn compare_sig(&mut self, f: FnId, old: &Sig) {
        let fun = &self.g.fns[f];
        if fun.derived() {
            // That of a tuple struct comes from its fields.
            return;
        }
        let name = self.g.name(fun.name).to_string();
        let new = guard(|| {
            let laid = self.by_trees(fun.module, |fx| fx.sig_by_trees(f));
            laid.unwrap_or(Err("not laid out"))
        });
        let new = match new {
            Ok(Ok(x)) => x,
            Ok(Err(gap)) => return eprintln!("BOTH gap {gap}: {name}"),
            Err(e) => return eprintln!("BOTH error {}: {name}", e.msg),
        };
        let mut same = Same::default();
        for (name, x) in &new.names {
            same.to.extend(old.names.iter().find(|y| y.0 == *name).map(|y| (*x, y.1)));
        }
        let pats = |x: &Sig| {
            let more = [&x.ret].into_iter().chain(&x.out).chain(&x.me);
            x.params.iter().chain(more).cloned().collect::<Vec<Pat>>()
        };
        let (news, olds) = (pats(&new), pats(old));
        let mut alike = |(a, b): (&Pat, &Pat)| {
            same.bound.clear();
            same.pat(a, b)
        };
        if news.len() == olds.len() && news.iter().zip(&olds).all(&mut alike) {
            eprintln!("BOTH same: {name}");
        } else {
            let l = |p: &[Pat]| p.iter().map(|p| p.l.clone()).collect::<Vec<_>>();
            let tys = |p: &[Pat]| {
                p.iter()
                    .flat_map(|p| &p.tys)
                    .map(|t| self.tn(*t))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let (a, b) = (tys(&olds), tys(&news));
            eprintln!("BOTH differs: {name}: old {:?} new {:?} with {a} new {b}", l(&olds), l(&news));
        }
        let ofs = |l: &[Pat]| l.iter().flat_map(|p| p.of.clone()).collect::<Vec<_>>();
        same.ofs(&name, "of", &ofs(&news), &ofs(&olds));
        same.ofs(&name, "whose", &new.of, &old.of);
        let asks = |x: &Sig| x.asks.iter().chain(&x.whole).cloned().collect::<Vec<Ask>>();
        same.asks(&name, asks(&new).iter().collect(), &asks(old).iter().collect::<Vec<_>>(), |a| self.ask_in_words(a));
        let mut there = regions_of_sig(old);
        there.extend(old.names.iter().map(|x| x.1));
        self.compare_lives(&name, &same, (&new.outlives, &old.outlives), (&new.types, &old.types), &there);
        let one = |x: &Option<Ask>| x.iter().cloned().collect::<Vec<Ask>>();
        let header = match (&one(&new.of_impl)[..], &one(&old.of_impl)[..]) {
            ([], []) => true,
            ([a], [b]) => same.ask(a, b),
            _ => false,
        };
        // As sets, in the old numbers.
        let set = |l: &[u32], same: &Same| {
            let mut l: Vec<u32> = l.iter().map(|x| same.old(*x)).collect();
            l.sort();
            l.dedup();
            l
        };
        let nobody = Same::default();
        let hides = |x: &Option<Hides>, same: &Same| {
            x.as_ref().map(|h| (h.all, h.uses, set(&h.may, same), set(&h.outlives, same)))
        };
        let late = |x: &Sig, same: &Same| {
            let there = regions_of_sig(x);
            let l: Vec<u32> = there.into_iter().filter(|i| x.late.get(*i as usize) == Some(&true)).collect();
            set(&l, same)
        };
        let left_out = |x: &Option<Input>, same: &Same| match x {
            Some(Input::Own(x)) => Some(same.old(x + 1)),
            Some(Input::Static) => Some(STATIC),
            _ => None,
        };
        let tell = |what: &str, a: String, b: String| {
            if a == b {
                eprintln!("BOTH {what} same: {name}");
            } else {
                eprintln!("BOTH {what} differs: {name}: old {a} new {b}");
            }
        };
        let says = |a: &Option<Ask>| {
            a.as_ref()
                .is_some_and(|a| !a.lifes.is_empty() || a.args.iter().any(|p| !p.l.is_empty()))
        };
        // `impl Iter for X<'a>`: the old reading goes on behind the `for` and takes what `X` is given for what `Iter`
        // is.
        let odd = |a: &Ask| a.types.len() as u32 + 1 != self.g.traits[a.tr].np;
        if old.of_impl.as_ref().is_some_and(odd) {
            eprintln!("BOTH header odd: {name}");
        } else if !header && (says(&new.of_impl) || says(&old.of_impl)) {
            eprintln!("BOTH header differs: {name}: old {:?} new {:?}", old.of_impl, new.of_impl);
        }
        tell("hides", format!("{:?}", hides(&old.hides, &nobody)), format!("{:?}", hides(&new.hides, &same)));
        tell("late", format!("{:?}", late(old, &nobody)), format!("{:?}", late(&new, &same)));
        tell(
            "left out",
            format!("{:?}", left_out(&old.left_out, &nobody)),
            format!("{:?}", left_out(&new.left_out, &same)),
        );
        let lasting = |x: &Sig, same: &Same| {
            let l = x.lasting.iter();
            let mut l: Vec<_> = l.map(|x| (x.0, set(&x.1, same), same.old(x.2))).collect();
            l.sort();
            l
        };
        tell("lasting", format!("{:?}", lasting(old, &nobody)), format!("{:?}", lasting(&new, &same)));
    }
}
/// The lifetimes in the types of a signature.
fn regions_of_sig(x: &Sig) -> Vec<u32> {
    let mut l: Vec<u32> = x
        .params
        .iter()
        .chain([&x.ret])
        .flat_map(regions_in)
        .filter(|x| *x < BOUND)
        .collect();
    l.sort();
    l.dedup();
    l
}
/// The numbers of one reading may be others than those of the other one, but one for one.
#[derive(Default)]
struct Same {
    to: Vec<(u32, u32)>,
    /// Of what is compared now.
    bound: Vec<(u32, u32)>,
}
impl Same {
    /// Says it, if it has a name.
    fn head(&mut self, name: &str, new: &Head, old: &Head) -> bool {
        let tell = |what: String| {
            if !name.is_empty() {
                eprintln!("BOTH head {what}");
            }
        };
        let lists = |l: &[Pat]| l.iter().map(|p| p.l.clone()).collect::<Vec<_>>();
        let args = new.args.len() == old.args.len() && new.args.iter().zip(&old.args).all(|(a, b)| self.pat(a, b));
        if !args || !self.regions(&new.lifes, &old.lifes) {
            let (a, b) = (lists(&old.args), lists(&new.args));
            tell(format!("differs: {name}: old {:?} {a:?} new {:?} {b:?}", old.lifes, new.lifes));
            return false;
        }
        tell(format!("same: {name}"));
        for (item, b) in &old.items {
            match new.items.iter().find(|x| x.0 == *item) {
                Some((_, a)) if self.pat(a, b) => tell(format!("item same: {name}")),
                x => tell(format!("item differs: {name}: old {:?} new {:?}", b.l, x.map(|x| &x.1.l))),
            }
        }
        true
    }
    /// What both say of projections.
    fn ofs(&mut self, name: &str, what: &str, new: &[lifetimes::Of], old: &[lifetimes::Of]) {
        for a in old {
            let is = new.iter().find(|b| b.ty == a.ty);
            let same = is.is_some_and(|b| {
                self.regions(&b.lifes, &a.lifes)
                    && b.args.len() == a.args.len()
                    && b.args.iter().zip(&a.args).all(|(x, y)| self.pat(x, y))
            });
            if same {
                eprintln!("BOTH {what} same: {name}");
            } else {
                eprintln!("BOTH {what} differs: {name}: old {a:?} new {is:?}");
            }
        }
        for b in new.iter().filter(|b| !old.iter().any(|a| a.ty == b.ty)) {
            eprintln!("BOTH {what} more: {name}: {b:?}");
        }
    }
    /// `tell`: the demand in words.
    fn asks(&mut self, name: &str, mut left: Vec<&Ask>, olds: &[&Ask], tell: impl Fn(&Ask) -> String) {
        for a in olds {
            let found = left.iter().position(|b| self.ask(b, a));
            let near = || left.iter().find(|b| b.who == a.who && b.tr == a.tr);
            match found {
                Some(i) => {
                    left.remove(i);
                    eprintln!("BOTH same ask: {name}");
                }
                None => eprintln!("BOTH ask differs: {name}: {}: old {a:?} new {:?}", tell(a), near()),
            }
        }
        for a in left {
            eprintln!("BOTH ask more: {name}: {}: {a:?}", tell(a));
        }
    }
    fn old(&self, x: u32) -> u32 {
        // `PERHAPS` stays beside the number.
        let (x, perhaps) = if x < BOUND { (x & !PERHAPS, x & PERHAPS) } else { (x, 0) };
        self.to.iter().find(|p| p.0 == x).map_or(x, |p| p.1) | perhaps
    }
    fn regions(&mut self, a: &[u32], b: &[u32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| self.region(*x, *y))
    }
    fn region(&mut self, x: u32, y: u32) -> bool {
        if x == STATIC || y == STATIC || x >= BOUND || y >= BOUND {
            // Those that a demand or a parameter binds have numbers.
            let known = self.bound.iter().find(|p| p.0 == x || p.1 == y).copied();
            return x == y && known.is_none()
                || is_bound(x)
                    && is_bound(y)
                    && (x == BOUND) == (y == BOUND)
                    && known.unwrap_or_else(|| {
                        self.bound.push((x, y));
                        (x, y)
                    }) == (x, y);
        }
        let known = self.to.iter().find(|p| p.0 == x || p.1 == y).copied();
        known.unwrap_or_else(|| {
            self.to.push((x, y));
            (x, y)
        }) == (x, y)
    }
    fn pat(&mut self, a: &Pat, b: &Pat) -> bool {
        a.l.len() == b.l.len()
            && a.l.iter().zip(&b.l).all(|(x, y)| match (slot(*x), slot(*y)) {
                (Slot::Region(x), Slot::Region(y)) => self.region(x, y),
                (Slot::Param(x), Slot::Param(y)) => x == y,
                (Slot::Proj(x), Slot::Proj(y)) => a.tys.get(x as usize) == b.tys.get(y as usize),
                _ => false,
            })
    }
    /// What did not fit leaves no trace.
    fn ask(&mut self, a: &Ask, b: &Ask) -> bool {
        let before = self.to.len();
        self.bound.clear();
        let r = a.who == b.who
            && a.tr == b.tr
            // The old reading leaves out what a constant is.
            && a.types.len() == b.types.len()
            && a.types.iter().zip(&b.types).all(|(x, y)| x == y || *y == t::UNIT)
            && a.sugar == b.sugar
            && self.regions(&a.lifes, &b.lifes)
            && self.regions(&a.own, &b.own)
            && a.args.len() == b.args.len()
            && a.args.iter().zip(&b.args).all(|(a, b)| self.pat(a, b))
            && a.items.len() == b.items.len()
            && a.items.iter().zip(&b.items).all(|(a, b)| a.0 == b.0 && self.pat(&a.1, &b.1));
        if !r {
            self.to.truncate(before);
        }
        r
    }
}
impl G {
    /// Is the result `t` of a fn an `impl Trait` as a whole?
    fn opaque_result(&self, t: Ty) -> bool {
        mods(t) == 0 && t < LOCAL && matches!(self.tys[t as usize], Tk::Proj(it, _) if self.is_hidden(it))
    }
}
fn is_region(x: &u32) -> bool {
    matches!(slot(*x), Slot::Region(_))
}
/// A region that some `for<..>` binds.
fn is_bound(x: u32) -> bool {
    matches!(slot(x), Slot::Region(x) if x >= BOUND && x != UNKNOWN)
}
fn regions_in(p: &Pat) -> Vec<u32> {
    p.l.iter().copied().filter(|x| matches!(slot(*x), Slot::Region(_))).collect()
}
/// Is it an associated type, as it is written?
fn item_of(g: &G, t: Ty) -> bool {
    mods(t) == 0 && matches!(g.tys[(t & BASE) as usize], Tk::Proj(..))
}
/// The lists of parameters and the `where`s that say what fn `fun`, whose parameters end at `end`, asks for.
fn heads(g: &G, fun: &Func, end: u32) -> Vec<u32> {
    let mine = if fun.gt != 0 { fun.gt } else { own_list(g, fun.sig) };
    // Those of an impl are in its header.
    let (list, wh) = fun.of_trait().map_or((0, 0), |tr| {
        let x = &g.traits[tr];
        (x.lt.max(x.gt & !GC), g.find_where(x.tok))
    });
    vec![list, mine & !GC, wh, g.find_where(end + 1)]
}
