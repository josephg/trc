//! From what the text of a type says (said.rs) to the lifetimes in the places of the type as it is: an alias, `Self`
//! and an associated type are replaced by what they stand for, by going into their trees, never by reading a text
//! again.
use super::{
    lifetimes::{
        alone, impl_end, own_lifes, own_list, say_of, slot, Ask, Fields, Head, Hides, Needs, Pat, Sig, Slot, BOUND,
        HOLE, ITSELF, PARAM, PROJ, STATIC, UNKNOWN,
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
    fn gives(&self, takes: &[Option<u32>]) -> Scope<'_> {
        let binds = match takes {
            [Some(x), more @ ..] if more.iter().all(|y| *y == Some(*x)) => Binds::Around(*x),
            _ => Binds::Type,
        };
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
    /// What `Self` is, where no header of an impl says it: a struct with its own parameters; in a body what the
    /// signature says.
    itself: Option<Pat>,
    /// In the bounds of an associated type: that, and the lifetimes it has.
    item: Option<(Ty, Vec<u32>)>,
    im: Option<usize>,
    /// How many items that the impl gives are around what is laid out.
    deep: u32,
    /// The names of the fn that each use may take as it likes.
    late: Vec<u32>,
    /// What the header says: `Self: Tr<'a, X>`; of a fn of a trait that trait.
    of: Option<Ask>,
    me: Ty,
    /// What the type with arguments that is laid out has named so far in these: None for one that it binds.
    takes: Vec<Option<u32>>,
    /// Of the demand that is laid out: how many lifetimes it binds, those of `Fn(..)`, and what its result leaves out.
    bound: u32,
    /// As in `Record`.
    among: Vec<(u32, u32)>,
    bound_in: Vec<u32>,
    /// Those of a `for<..>` that has no node.
    bound_names: Vec<Region>,
    /// How long an object lives of which nothing says so: for ever, but in a body that is found out.
    unsaid: u32,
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
            itself: None,
            item: None,
            im,
            deep: 0,
            late: vec![],
            of: None,
            me,
            takes: vec![],
            bound: 0,
            among: vec![],
            bound_in: vec![],
            bound_names: vec![],
            unsaid: STATIC,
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
    /// The type that it is for.
    me: Ty,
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
    /// What its own list and its `where` ask.
    demands: Vec<Demand>,
    /// Where the type begins.
    at: u32,
}
/// The header of an impl, laid out: the same for each fn in it. Its lifetimes have the first numbers.
pub(super) struct HeaderLaid {
    header: Rc<HeaderTrees>,
    lifes: Vec<Region>,
    /// How many lifetimes have a number.
    n: u32,
    me: Pat,
    /// What the trait is given, as a demand of what the impl is for.
    of: Option<Ask>,
    said: Said,
    /// What follows from its types: `'a: 'b`, and `T: 'a`.
    implied: Said,
    /// See `Record::items`.
    items: Vec<(Ty, Ty)>,
}
/// The trees of a signature.
pub(super) struct SigTrees {
    params: Vec<Tree>,
    ret: Option<Tree>,
    /// What the fn asks for itself, and for one of a trait what that does.
    demands: Vec<Demand>,
    of_trait: Vec<Demand>,
    /// Each `impl Trait` in the result.
    hidden: Vec<Hidden>,
}
/// What the demands of an item say, in its numbers.
#[derive(Clone, Default)]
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
    /// The impl around it.
    around: Option<Rc<HeaderLaid>>,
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
        let r = guard(|| f(self));
        let r = self.heard(r).flatten();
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
    fn sig_trees(&mut self, f: FnId) -> Option<Rc<SigTrees>> {
        if let Some(x) = self.tl.known.sig_trees.get(&f) {
            return x.clone();
        }
        let r = self.read_sig_trees(f).map(Rc::new);
        self.tl.known.sig_trees.insert(f, r.clone());
        r
    }
    /// Does fn `f` of an impl say of lifetimes what the fn `tf` of the trait does, word for word but for the names?
    /// Then it fits. Their types have been compared.
    pub(super) fn says_the_same(&mut self, f: FnId, tf: FnId) -> bool {
        let g = self.g;
        let (mine, theirs) = (&g.fns[f], &g.fns[tf]);
        let (Some(im), Some(tr)) = (mine.home.as_impl(), theirs.of_trait()) else {
            return false;
        };
        let (Some(a), Some(b)) = (self.sig_trees(f), self.sig_trees(tf)) else {
            return false;
        };
        let Some(header) = self.header_trees(mine.imp as usize - 1) else {
            return false;
        };
        if mine.asyn || theirs.asyn || !a.hidden.is_empty() || !b.hidden.is_empty() || a.params.len() != b.params.len()
        {
            return false;
        }
        let names = |f: &Func| {
            let list = if f.gt != 0 { f.gt & !GC } else { own_list(g, f.sig) };
            if list == 0 {
                vec![]
            } else {
                own_lifes(g, list)
            }
        };
        let (my_names, their_names) = (names(mine), names(theirs));
        let of_trait = if g.traits[tr].lt == 0 {
            vec![]
        } else {
            own_lifes(g, g.traits[tr].lt)
        };
        let given = header.of_trait.as_ref().map_or(vec![], |t| t.parts().0);
        if my_names.len() != their_names.len() || of_trait.len() != given.len() {
            return false;
        }
        let count = g.traits[tr].np as u32 - 1;
        let mine_own = OwnTrait { tr, lifes: given.clone(), types: count };
        let theirs_own = OwnTrait { tr, lifes: of_trait.iter().map(|n| Life::Named(*n)).collect(), types: count };
        let lifes = of_trait.into_iter().zip(given);
        let lifes = lifes
            .chain(their_names.into_iter().zip(my_names.into_iter().map(Life::Named)))
            .collect();
        let mut types = g.trargs(tr, &g.timpls[im].args).to_vec();
        types.extend((mine.nig..mine.np).map(|i| Ty::param(i as u32)));
        let x = Renamed { lifes, types, mine: mine_own, theirs: theirs_own };
        let list = |f: &Func| g.tylist.slice(f.params as usize, f.nparams as usize);
        // A type in which no lifetime can stand says nothing, however it is written.
        let bare = |t: Ty| self.life_slots(t) == 0 && !g.hasj(t);
        let mut params = a.params.iter().zip(&b.params).zip(list(mine));
        let ret = match (&a.ret, &b.ret) {
            _ if bare(mine.ret) => true,
            (Some(a), Some(b)) => x.tree(g, a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        ret && params.all(|((a, b), t)| bare(*t) || x.tree(g, a, b))
            // It may ask for less.
            && a.demands.iter().all(|a| b.demands.iter().any(|b| x.demand(g, a, b)))
    }
    fn read_sig_trees(&mut self, f: FnId) -> Option<SigTrees> {
        let g = self.g;
        let (mut demands, mut of_trait, mut hidden) = (vec![], vec![], vec![]);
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
                            // `args: ...`
                            if fx.t() == k::DOT2 {
                                break;
                            }
                            fx.ty_unsized();
                        }
                        if !fx.eat(k::COMMA) && fx.p != end {
                            fx.err("expected `,` or `)`");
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
                    let (own, trait_heads) = heads(g, fun, end);
                    fx.read_demands(&own);
                    let demands_of_fn = fx.trees.demands.replace(vec![]);
                    fx.read_demands(&trait_heads);
                    of_trait = std::mem::replace(&mut fx.trees.demands, demands_of_fn)?;
                    fx.trees.nodes.truncate(nodes);
                    demands = fx.trees.demands.take()?;
                    hidden = std::mem::take(&mut fx.trees.hidden);
                    Some(())
                })
            })
            .flatten()?;
        let ret = if with_result { l.pop() } else { None };
        Some(SigTrees { params: l, ret, demands, of_trait, hidden })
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
    fn alias_tree(&mut self, a: AliasId) -> Option<Rc<AliasTree>> {
        if let Some(x) = self.tl.known.alias_trees.get(&a) {
            return x.clone();
        }
        let x = self.g.aliases[a];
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
        let ti = (x.for_tok != 0).then(|| &g.timpls[x.id]);
        self.enter_impl(x, ti.map(|t| t.tr), ti.map_or(t::UNIT, |t| t.args));
        if let Some(t) = ti {
            self.kb = (t.b0, t.nb);
        }
        if x.gt != 0 {
            self.generics(x.gt, 0, false);
        }
        self.p = if x.for_tok != 0 { x.for_tok + 1 } else { x.ty_tok };
        let mut demands = vec![];
        let mut me = t::UNIT;
        let l = self.trees_of(false, |fx| {
            me = fx.ty_unsized();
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
            let items = g.atys.slice(t.t0, t.nt as usize);
            items.iter().filter_map(|a| self.read_item_tree(im, a.name)).collect()
        });
        Some(HeaderTrees { me, this, of_trait, left_out, names, demands, items })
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
                let t = Ty::param(self.psc.len() as u32);
                let c = if g.tok(at - 1) == kw(s::CONST) {
                    self.cpar_ty(at)
                } else {
                    cgen::NO_CONST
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
        let (mut ty, mut hidden, mut demands) = (t::UNIT, vec![], vec![]);
        let tree = starts
            .then(|| {
                self.trees_of(false, |fx| {
                    (fx.trees.gives, fx.trees.demands) = (true, Some(vec![]));
                    ty = fx.ty_unsized();
                    hidden = std::mem::take(&mut fx.trees.hidden);
                    let (nodes, wh) = (fx.trees.nodes.len(), if fx.t() == kw(s::WHERE) { fx.p } else { 0 });
                    (fx.trees.gives, fx.trees.demands) = (false, Some(vec![]));
                    fx.read_demands(&[if q == list { 0 } else { list }, wh]);
                    demands = fx.trees.demands.take()?;
                    fx.trees.nodes.truncate(nodes);
                    Some(())
                })
            })
            .flatten();
        self.gat = gat;
        self.psc.truncate(around);
        // An `impl Trait` in it is none of this reader's.
        let x = g.impl_at(im);
        let ti = &g.timpls[x.id];
        let it = ATyId::of(g.names.get(Owner::of_trait(ti.tr), name).ty);
        let known = g.iitems[(ti.items + g.iitem(it.def(), ti.tr)) as usize];
        Some(ItemTree {
            name,
            ty: if known.is_none() { ty } else { known.ty() },
            tree: tree?.pop()?,
            names,
            hidden,
            demands,
            at: q + 1,
        })
    }
    fn region_of(&mut self, x: Life, scope: &Scope, w: &mut Laying) -> u32 {
        let mut at = Some(scope);
        // Those within `Fn(..)` and pointers to fns count for the result of these.
        let mut counts = true;
        let r = match x {
            Life::Static => {
                w.takes.push(Some(STATIC));
                let mut around = scope.around;
                counts = !scope.binds.in_call();
                while let Some(s) = around {
                    counts &= !s.binds.in_call();
                    around = s.around;
                }
                STATIC
            }
            Life::LeftOut if scope.binds.by_type() => {
                w.takes.push(None);
                return if let Binds::Around(x) = scope.binds { x } else { BOUND };
            }
            Life::Header(_) if scope.binds.by_type() => return BOUND,
            Life::OfObject => {
                w.takes.push(None);
                return BOUND;
            }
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
            Life::Named(_) | Life::Header(_) => loop {
                // One that nothing around declares is that of a `for<..>` which the type begins with.
                let Some(s) = at else {
                    w.takes.push(None);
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
                    w.takes.push((r.is < BOUND).then_some(r.is));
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
            if w.item.as_ref().is_some_and(|x| x.0 == t) {
                self.lay_item_itself(w, out);
                return Ok(());
            }
            // Only its defaults may name one.
            return if g.life_slots(t) == 0 {
                self.unknown(t, &mut out.l, &mut out.tys);
                Ok(())
            } else if mods(t) == 0 && !self.opened(t).open && self.opened(t).n == 0 {
                self.lay_parts(t, &[], &[], scope, w.unsaid, w, out)
            } else {
                self.not_laid(format!("nothing is written of `{}`", self.tn(t)));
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
                    self.not_laid(format!("`{}` is given something, but is no type of its own", self.tn(t)));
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
                    self.not_laid(format!("`{}` is written with {} of {} lifetimes", self.tn(t), lifes.len(), o.n));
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
                    let n = o.parts.len();
                    self.not_laid(format!("`{}` is written with {} of {n} types", self.tn(t), types.len()));
                    return Err("number of types");
                }
                let own: Vec<u32> = out.l[out.l.len() - o.n as usize..].to_vec();
                self.lay_parts(own_type, &own, &types, scope, within, w, out)
            }
            // `Al<_>` in a body: as with an item.
            Of::Alias { args, .. } if args.is_local() => {
                out.l.push(HOLE);
                Ok(())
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
                self.lay(t, &alias.tree, &of, w.unsaid, w, out)
            }
            Of::This if w.itself.is_some() => {
                w.itself.iter().for_each(|p| out.add(p));
                Ok(())
            }
            Of::Hole => {
                out.l.push(HOLE);
                Ok(())
            }
            Of::This => match w.this.clone() {
                Some((header, lifes)) => self.lay(t, &header.this, &Scope::of(lifes), w.unsaid, w, out),
                None => {
                    self.unknown(t, &mut out.l, &mut out.tys);
                    Ok(())
                }
            },
            // A pointer to a fn with a `_` in it says only what is known of it there.
            Of::Pointer if t.is_local() => {
                out.l.push(HOLE);
                Ok(())
            }
            Of::Pointer => {
                let Tk::FnPtr(e, _) = (if mods(t) == 0 { g.tys[t] } else { Tk::Prim }) else {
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
                        self.lay(*t, tree, &inner, w.unsaid, w, out)?;
                        if numbered {
                            w.takes_in(&out.l[from..]);
                        }
                    } else if numbered {
                        w.bound_out = Some(w.only_bound());
                        self.lay(*t, tree, &inner, w.unsaid, w, out)?;
                    } else {
                        let gives = inner.gives(&w.takes);
                        self.lay(*t, tree, &gives, w.unsaid, w, out)?;
                    }
                }
                (w.takes, w.bound_out) = (takes, None);
                Ok(())
            }
            // `<_ as Tr<'a>>::Item` in a body: what it is there says all.
            Of::Item { args, .. } if args.is_local() => {
                out.l.push(HOLE);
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
                    Some(a) => self.object_of_part(g.adts[a].ty.def(), i as u32, own, w.unsaid),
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
                self.lay(*part, &Tree::nothing(), scope, w.unsaid, w, out)?;
                continue;
            };
            let x = &g.adts[adt];
            let defaults = self.defaults_of(x.gt, x.module);
            let names = if x.lt == 0 { vec![] } else { own_lifes(g, x.lt) };
            let lifes = names.into_iter().zip(own);
            let lifes = lifes.map(|(name, is)| Region { life: Life::Named(name), is: *is }).collect();
            let trees = types.iter().map(|x| (x.clone(), scope)).collect();
            let tree = defaults.get(i).cloned().flatten();
            // Said by nobody: a default in one of its own arguments.
            let Some((_, tree)) = tree else {
                self.lay(*part, &Tree::nothing(), scope, w.unsaid, w, out)?;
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
        let Tk::Proj(it, _) = g.tys[t.base()] else {
            return UNKNOWN;
        };
        let start = g.atys[it].tok;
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
        let items = match g.tys[t.base()] {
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
                Some(tree) => self.lay(t, tree, &inner, w.unsaid, w, out)?,
                None => self.unknown(t, &mut out.l, &mut out.tys),
            }
        }
        for (it, t) in items.iter().zip(gives) {
            let named = types.iter().find(|x| bind(x) == Some(g.atys[*it].name));
            match if calls { given.next() } else { named } {
                Some(tree) if calls => {
                    let gives = inner.gives(&w.takes);
                    self.lay(t, tree, &gives, w.unsaid, w, out)?
                }
                Some(tree) => self.lay(t, tree, &inner, w.unsaid, w, out)?,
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
        (it, args): (ATyId, Ty),
        tree: &Tree,
        scope: &Scope,
        w: &mut Laying,
        out: &mut Pat,
    ) -> Result<(), Gap> {
        let g = self.g;
        let written = t;
        // The impl around it may say itself what it is.
        let by_impl = self.item_of_impl(it, args);
        // That may be the same item of another type: `type T = <&'a A as Tr>::T` in an impl for `&'a W<A>`.
        let of_other = by_impl.is_some_and(|is| is != written);
        let t = match by_impl {
            // One with lifetimes of its own stays what it is in the type, too.
            Some(is) if g.own_life_count(it) == 0 => is,
            _ if !t.is_local() && g.hasj(t) => self.nz(t),
            _ => t,
        };
        self.is_item(written, t);
        let x = &g.atys[it];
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
                        Some(i) => self.object_of_part(mkdef(d::TRAIT, tr.bits()), i as u32, &regions, w.unsaid),
                        None => STATIC,
                    };
                    self.lay(*t, tree, scope, object, w, out)?
                }
                (None, Some(p)) => out.add(p),
                // `Self::Item` in an impl.
                _ if i == 0 && w.this.is_some() && *t == w.me => {
                    let (header, lifes) = w.this.clone().ok_or("no impl")?;
                    self.lay(*t, &header.this, &Scope::of(lifes), w.unsaid, w, out)?;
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
                // `type Next = <Self as Next>::Next` says nothing.
                if w.deep > lifetimes::ITEMS_DEEP {
                    return Err("an item that is itself");
                }
                w.deep += 1;
                let r = self.lay(t, &item.tree, &Scope::of(lifes), w.unsaid, w, out);
                w.deep -= 1;
                return r;
            }
        }
        let mut lists = vec![];
        for (t, tree) in more.iter().zip(&trees[own_types..]) {
            let from = out.l.len();
            self.lay(*t, tree, scope, w.unsaid, w, out)?;
            lists.push((*t, out.l.split_off(from)));
        }
        let o = self.opened(t);
        let stays = matches!(g.tys[t.base()],Tk::Proj(x,a)if x  ==  it  &&  mods(t) ==  0  && !(of_other  &&  self.is_of_other(it,a,&of)));
        if o.open && stays {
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
            self.not_laid(format!("no impl gives {item} of {types} for `{t}`"));
            return Err("item that no impl gives");
        };
        out.l.extend(l);
        Ok(())
    }
    /// Is the item `it` with the arguments `a` that of other types than `of`?
    fn is_of_other(&mut self, it: ATyId, a: Ty, of: &[Ty]) -> bool {
        let (of_trait, _) = self.item_args(it, a);
        *self.g.trargs(self.g.trait_of(it), &of_trait) != *of
    }
    /// The type `t` of the signature is `is` here, though it is still written as a projection.
    fn is_item(&mut self, t: Ty, is: Ty) {
        let t = if !t.is_local() && self.g.hasj(t) {
            self.nz_or(t)
        } else {
            t
        };
        let c = self.slo.rec.as_mut().unwrap();
        if t != is && !t.is_local() && item_of(self.g, t) && c.items.iter().all(|x| x.0 != t) {
            c.items.push((t, is));
        }
    }
    /// Which item of the impl `im` around it, with this header, says what `it` is for these types, if that impl does:
    /// for its own parameters.
    fn item_of_own(&mut self, header: &HeaderTrees, im: Option<usize>, it: ATyId, of: &[Ty]) -> Option<usize> {
        let g = self.g;
        let (tr, x) = (g.trait_of(it), g.impl_at(im?));
        if x.for_tok == 0 || g.timpls[x.id].tr != tr {
            return None;
        }
        // Often its bounds alone say what some of its parameters are, so nothing is chosen here.
        if *g.trargs(tr, &g.timpls[x.id].args) != *of {
            return None;
        }
        header.items.iter().position(|y| y.name == g.atys[it].name)
    }
    /// The lifetimes in the parameters and the result of fn `f`, from their trees.
    fn laid_sig(&mut self, f: FnId) -> Result<Laid, Gap> {
        let g = self.g;
        let fun = &g.fns[f];
        let trees = self.sig_trees(f).ok_or("signature not read")?;
        let im = (fun.imp as usize).checked_sub(1);
        let mut w = Laying::new(im, fun.self_ty);
        let around = match im {
            Some(im) => Some(self.header_laid(im).ok_or("header not laid out")?),
            None => None,
        };
        let mine = if fun.gt != 0 { fun.gt } else { own_list(g, fun.sig) };
        let mut lifes = vec![];
        if let Some(x) = &around {
            w.n = x.n;
            lifes.clone_from(&x.lifes);
            (w.this, w.of) = (Some((x.header.clone(), x.lifes.clone())), x.of.clone());
            self.slo.rec.as_mut().unwrap().items.clone_from(&x.items);
        } else if let Some(tr) = fun.of_trait().filter(|tr| g.traits[*tr].lt != 0) {
            w.number(own_lifes(g, g.traits[tr].lt).into_iter().map(Life::Named), &mut lifes);
        }
        if mine & !GC != 0 {
            w.number(own_lifes(g, mine & !GC).into_iter().map(Life::Named), &mut lifes);
        }
        // Of them those that nothing is asked of.
        w.late = self.late_names(mine & !GC, g.find_where(fun.sig + g.tok(fun.sig).payload() + 1));
        if let Some(tr) = fun.of_trait() {
            let names = lifes.iter().filter_map(|r| match r.life {
                Life::Named(name) => Some((name, r.is)),
                _ => None,
            });
            let names = Sig { names: names.collect(), ..Default::default() };
            w.of = Some(self.own_trait(tr, &names));
        }
        let scope = Scope { here: true, ..Scope::of(lifes) };
        // What a `T::Item` leaves out other bounds say.
        let mut said = self.lay_demands(&trees.demands, &scope, &mut w)?;
        said.add(self.lay_demands(&trees.of_trait, &scope, &mut w)?);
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
        // The rest that a C-variadic fn takes has no text: `args: ...`, or only `...` where it is no parameter.
        if !(params.len()..=params.len() + fun.vari as usize).contains(&types.len()) {
            return Err("number of parameters");
        }
        for t in &types[params.len()..] {
            let mut p = Pat::default();
            self.unknown(*t, &mut p.l, &mut p.tys);
            params.push(p);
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
            let future = g.tys[fun.ret.base()];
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
        let known = self.fill_said(&mut said, around.as_ref().map_or(&[], |x| &x.said.asks));
        if let Some(x) = &around {
            let mut all = x.said.clone();
            all.add(std::mem::take(&mut said));
            said = all;
        }
        for p in params.iter_mut().chain([&mut ret]).chain(&mut out) {
            self.fill_by_bounds(p, &known);
            self.say_by_bounds(p, &known);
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
        Ok(Laid {
            n: w.n + 1,
            left_out,
            around,
            out,
            hides,
            names: names.collect(),
            params,
            ret,
            said,
        })
    }
    /// `known_sig` from trees.
    pub(super) fn sig_by_trees(&mut self, f: FnId) -> Result<Sig, Gap> {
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
            me: x.around.as_ref().map(|x| x.me.clone()),
            of_impl: x.around.as_ref().and_then(|x| x.of.clone()),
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
        if let Some(x) = &x.around {
            r.outlives.extend_from_slice(&x.implied.outlives);
            r.types.extend_from_slice(&x.implied.types);
        }
        let mine = if fun.gt != 0 { fun.gt } else { own_list(g, fun.sig) };
        let wh = g.find_where(fun.sig + g.tok(fun.sig).payload() + 1);
        Ok(self.finish_sig(fun, r, mine & !GC, wh))
    }
    /// `known_fields` from trees.
    pub(super) fn fields_by_trees(&mut self, id: AdtId) -> Option<Fields> {
        let laid = self.read_in(self.g.adts[id].module, |fx| fx.laid_fields(id));
        match laid.unwrap_or(Err("an error in it")) {
            Ok(r) => r,
            Err(gap) => {
                self.not_laid(format!("the fields of `{}`: {gap}", self.g.name(self.g.adts[id].name)));
                None
            }
        }
    }
    fn laid_fields(&mut self, id: AdtId) -> Result<Option<Fields>, Gap> {
        let g = self.g;
        let a = g.adts[id];
        self.enter_adt(&a);
        let (mut at, mut demands, mut whole) = (vec![], vec![], false);
        let trees = self.trees_of(false, |fx| {
            whole = fx
                .each_field(id, &mut |fx| {
                    at.push(fx.p);
                    fx.ty_unsized();
                })
                .is_some();
            let nodes = fx.trees.nodes.len();
            fx.trees.demands = Some(vec![]);
            fx.read_demands(&[a.lt.max(a.gt & !GC), a.wh]);
            fx.trees.nodes.truncate(nodes);
            demands = fx.trees.demands.take()?;
            Some(())
        });
        let trees = trees.filter(|l| whole && l.len() == a.nf as usize).ok_or("not read")?;
        self.start_record(&[], None);
        let mut w = Laying::new(None, a.ty);
        let mut lifes = vec![];
        if a.lt != 0 {
            w.number(own_lifes(g, a.lt).into_iter().map(Life::Named), &mut lifes);
        }
        let own = (1..=w.n).chain((0..a.np).map(|i| PARAM | i)).collect();
        w.itself = Some(Pat { l: own, ..Default::default() });
        let scope = Scope::of(lifes);
        let mut said = self.lay_demands(&demands, &scope, &mut w)?;
        let known = self.fill_said(&mut said, &[]);
        let mut r = Fields { at, n: w.n + 1, ..Default::default() };
        for (f, tree) in g.fields.slice(a.f0 as usize, a.nf as usize).iter().zip(&trees) {
            let mut p = Pat::default();
            self.lay(f.ty, tree, &scope, STATIC, &mut w, &mut p)?;
            let mut p = self.said_by_bounds(p, &known);
            self.fill_by_bounds(&mut p, &known);
            r.l.push(p);
        }
        (r.outlives, r.types) = (said.outlives, said.types);
        r.outlives.append(&mut w.among);
        Ok(self.finish_fields(id, r))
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
    /// `C::Out` with `C: Tr<Self::Item>`: what that `Self::Item` has only the bound says.
    fn say_by_bounds(&mut self, p: &mut Pat, asks: &[Ask]) {
        let g = self.g;
        for t in p.tys.clone() {
            let Tk::Proj(it, a) = g.tys[t.base()] else {
                continue;
            };
            if mods(t) != 0 || p.of.iter().any(|x| x.ty == t) || g.is_hidden(it) || g.atys[it].np != 0 {
                continue;
            }
            let (tr, of) = (g.trait_of(it), g.trargs(g.trait_of(it), &a));
            let same = |x: &&Ask| x.who == of[0] && x.tr == tr && super::regions::given_these(g, x, &of[1..]);
            // Or that of a trait below it: `C: Sub<Self::Item>` with `trait Sub<X>: Tr<X>`.
            let ask = asks.iter().find(same).cloned().or_else(|| {
                let mut below = asks.iter().filter(|x| x.who == of[0]);
                below.find_map(|x| self.above_with(x, tr, Some(&of[1..]), 0))
            });
            let Some(ask) = ask else { continue };
            let says = |p: &Pat| p.l.iter().any(is_region) && !p.l.contains(&UNKNOWN);
            if ask.args.len() + 1 != of.len() || !ask.args.iter().any(says) || self.life_slots(of[0]) != 0 {
                continue;
            }
            let mut who = Pat::default();
            self.unknown(of[0], &mut who.l, &mut who.tys);
            let args = std::iter::once(who).chain(ask.args.iter().cloned()).collect();
            p.of.push(lifetimes::Of { ty: t, lifes: ask.lifes.clone(), args });
        }
    }
    /// What the demands leave out of a `T::Item` others among them say. Gives those about parameters.
    /// `around`: those of the impl around it, which are filled.
    fn fill_said(&mut self, said: &mut Said, around: &[Ask]) -> Vec<Ask> {
        let asks = std::mem::take(&mut said.asks);
        let (mut whole, mut asks): (Vec<Ask>, Vec<Ask>) = asks.into_iter().partition(|a| !a.own.is_empty());
        let mut known = asks.clone();
        known.extend(around.iter().filter(|a| a.own.is_empty()).cloned());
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
        let ti = &g.timpls[x.id];
        let types = g.trargs(ti.tr, &ti.args).to_vec();
        let scope = Scope::of(lifes);
        let mut a = Ask::plain(types[0], ti.tr);
        let (lifes, trees) = tree.parts();
        a.lifes = lifes.iter().map(|x| self.region_of(*x, &scope, w)).collect();
        a.types = types[1..].to_vec();
        let mut me = Pat::default();
        self.lay(types[0], &header.this, &scope, w.unsaid, w, &mut me)?;
        for (i, t) in types[1..].iter().enumerate() {
            let mut p = Pat::default();
            if let Some(tree) = trees.get(i) {
                let object = self.object_of_part(mkdef(d::TRAIT, ti.tr.bits()), i as u32, &a.lifes, w.unsaid);
                self.lay(*t, tree, &scope, object, w, &mut p)?;
            } else {
                // The default may repeat what is in them, so their open types have numbers in one list.
                let mut before = Pat::default();
                let mut lists = vec![];
                for q in [&me].into_iter().chain(&a.args) {
                    before.add(q);
                    lists.push(std::mem::take(&mut before.l));
                }
                let given = (&types[..=i], &a.lifes[..], &lists[..]);
                p = if self.lay_default(ti.tr, i, given, &mut before) {
                    alone(before.l, &before.tys, &before.of)
                } else {
                    self.unknown(*t, &mut p.l, &mut p.tys);
                    p
                };
            }
            a.args.push(p);
        }
        w.of = Some(a);
        w.inputs.clear();
        // What it says of its own types holds from the beginning.
        for item in &header.items {
            let it = ATyId::of(g.names.get(Owner::of_trait(ti.tr), item.name).ty);
            if g.atys[it].np == 0 && g.own_life_count(it) == 0 {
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
    /// The header of impl `i`, laid out where that is.
    fn header_laid(&mut self, i: usize) -> Option<Rc<HeaderLaid>> {
        if let Some(x) = self.tl.known.laid_headers.get(&i) {
            return x.clone();
        }
        // One that is being laid out needs nothing of itself.
        self.tl.known.laid_headers.insert(i, None);
        let laid = self.in_impl(i, |fx| fx.lay_out_header(i));
        let r = match laid.unwrap_or(Err("an error in it")) {
            Ok(x) => Some(Rc::new(x)),
            Err(gap) => {
                self.not_laid(format!("the header of an impl: {gap}"));
                None
            }
        };
        self.tl.known.laid_headers.insert(i, r.clone());
        r
    }
    /// What `f` finds out with the names and bounds of impl `i`.
    fn in_impl<R>(&mut self, i: usize, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let g = self.g;
        let x = g.impl_at(i);
        self.read_in(x.module, |fx| {
            fx.reset();
            fx.module = x.module;
            let ti = (x.for_tok != 0).then(|| &g.timpls[x.id]);
            fx.enter_impl(x, ti.map(|t| t.tr), ti.map_or(t::UNIT, |t| t.args));
            if let Some(t) = ti {
                (fx.self_ty, fx.kb) = (g.trargs(t.tr, &t.args)[0], (t.b0, t.nb));
            }
            if x.gt != 0 {
                fx.generics(x.gt, 0, false);
            }
            f(fx)
        })
    }
    fn lay_out_header(&mut self, i: usize) -> Result<HeaderLaid, Gap> {
        let header = self.header_trees(i).ok_or("header not read")?;
        self.start_record(&[], Some(i));
        let mut w = Laying::new(Some(i), header.me);
        let mut lifes = vec![];
        w.number(header.names.iter().map(|n| Life::Named(*n)), &mut lifes);
        w.number((0..header.left_out).map(Life::Header), &mut lifes);
        w.this = Some((header.clone(), lifes.clone()));
        self.lay_header(i, &mut w)?;
        let scope = Scope::of(lifes.clone());
        let mut said = self.lay_demands(&header.demands, &scope, &mut w)?;
        let known = self.fill_said(&mut said, &[]);
        let mut me = Pat::default();
        self.lay(header.me, &header.this, &scope, STATIC, &mut w, &mut me)?;
        // `impl<'a, T: Tr<'a>> From<X<'a, T>> for [T::Item; 4]`
        self.fill_by_bounds(&mut me, &known);
        let mut of = w.of.take();
        for p in of.iter_mut().flat_map(|a| &mut a.args) {
            self.fill_by_bounds(p, &known);
        }
        // Of what the impl is for holds what its type asks, and of what its trait is given.
        let mut implied = Said::default();
        self.implied(header.me, &me.l, &me.tys, &mut implied.outlives, &mut implied.types);
        for (t, p) in of.iter().flat_map(|a| a.types.iter().zip(&a.args)) {
            self.implied(*t, &p.l, &p.tys, &mut implied.outlives, &mut implied.types);
        }
        said.outlives.append(&mut w.among);
        let items = std::mem::take(&mut self.slo.rec.as_mut().unwrap().items);
        Ok(HeaderLaid { header, lifes, n: w.n, me, of, said, implied, items })
    }
    /// The header of trait impl number `i` and what it asks for.
    fn laid_needs(&mut self, i: usize) -> Result<Needs, Gap> {
        let x = self.header_laid(i).ok_or("header not laid out")?;
        let of = x.of.clone().ok_or("no trait")?;
        self.start_record(&[], Some(i));
        self.slo.rec.as_mut().unwrap().items.clone_from(&x.items);
        let mut w = Laying::new(Some(i), of.who);
        w.n = x.n;
        let (header, lifes) = (&x.header, &x.lifes);
        (w.this, w.of) = (Some((header.clone(), lifes.clone())), Some(of.clone()));
        let known: Vec<Ask> = x.said.asks.iter().filter(|a| a.own.is_empty()).cloned().collect();
        let mut head = Head { lifes: of.lifes, args: vec![x.me.clone()], ..Default::default() };
        head.args.extend(of.args);
        for item in &header.items {
            let mut scope = Scope::of(lifes.clone());
            let own = item.names.iter().zip(1..);
            scope
                .lifes
                .extend(own.map(|(n, i)| Region { life: Life::Named(*n), is: BOUND + i }));
            let mut p = Pat::default();
            self.lay(item.ty, &item.tree, &scope, STATIC, &mut w, &mut p)?;
            self.fill_by_bounds(&mut p, &known);
            head.items.push((item.name, p));
        }
        head.n = w.n + 1;
        let (asks, whole) = x.said.asks.iter().cloned().partition(|a| a.own.is_empty());
        Ok(Needs {
            head: Rc::new(head),
            asks,
            whole,
            outlives: x.said.outlives.clone(),
            types: x.said.types.clone(),
        })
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
            self.lay(x.ty, tree, &inner, w.unsaid, w, &mut p)?;
        } else if w.item.as_ref().is_some_and(|item| item.0 == x.ty) {
            self.lay_item_itself(w, &mut p);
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
                    Some(tree) => self.lay(*t, tree, &inner, w.unsaid, w, &mut p)?,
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
                        self.object_of_part(mkdef(d::TRAIT, x.tr.bits()), r.args.len() as u32, &r.lifes, w.unsaid)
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
            let Some((_, t)) = items.as_slice().first().filter(|x| g.atys[x.0].name == name) else {
                continue;
            };
            items.next();
            let own: Vec<u32> = own.into_iter().map(|x| self.region_of(x, &inner, w)).collect();
            let mut p = Pat::default();
            self.lay(*t, types.last().ok_or("no type behind a `=`")?, &inner, w.unsaid, w, &mut p)?;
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
    /// `known_sig` for the checker, from trees.
    pub(super) fn known_by_trees(&mut self, f: FnId) -> Option<Rc<Sig>> {
        let r = self.read_in(self.g.fns[f].module, |fx| fx.sig_by_trees(f))?;
        r.map_err(|gap| self.not_laid(gap.to_string())).ok().map(Rc::new)
    }
    /// What could not be laid out: a body that needs it is undecided, and says why.
    #[cold]
    #[track_caller]
    pub(super) fn not_laid(&mut self, what: String) {
        self.tl.known.unread.push((std::panic::Location::caller(), what));
    }
    /// `known_needs` from trees.
    pub(super) fn known_needs(&mut self, im: TImplId) -> Option<Rc<Needs>> {
        if let Some(x) = self.tl.known.laid.get(&im) {
            return x.clone();
        }
        // One that is being laid out needs nothing of itself.
        self.tl.known.laid.insert(im, None);
        let r = match self.impl_of_trait(im) {
            Some(i) => match self.laid_needs_there(i) {
                Ok(x) => Some(x),
                Err(gap) => {
                    self.not_laid(format!("the header of `{}`: {gap}", self.name_of_impl(im)));
                    None
                }
            },
            None => Some(Needs { head: Rc::new(self.head_of(im)), ..Default::default() }),
        };
        let r = r.map(Rc::new);
        self.tl.known.laid.insert(im, r.clone());
        r
    }
    /// `laid_needs` where impl number `i` is.
    pub(super) fn laid_needs_there(&mut self, i: usize) -> Result<Needs, String> {
        let laid = self.in_impl(i, |fx| fx.laid_needs(i));
        laid.unwrap_or(Err("not laid out")).map_err(str::to_string)
    }
    pub(super) fn name_of_impl(&self, im: TImplId) -> String {
        let (g, ti) = (self.g, &self.g.timpls[im]);
        format!("{} for {}", g.name(g.traits[ti.tr].name), self.tn(g.trargs(ti.tr, &ti.args)[0]))
    }
}
impl G {
    /// Is the result `t` of a fn an `impl Trait` as a whole?
    fn opaque_result(&self, t: Ty) -> bool {
        mods(t) == 0 && t.is_row() && matches!(self.tys[t], Tk::Proj(it, _) if self.is_hidden(it))
    }
}
fn is_region(x: &u32) -> bool {
    matches!(slot(*x), Slot::Region(_))
}
/// A region that some `for<..>` binds.
pub(super) fn is_bound(x: u32) -> bool {
    matches!(slot(x), Slot::Region(x) if x >= BOUND && x != UNKNOWN)
}
pub(super) fn regions_in(p: &Pat) -> Vec<u32> {
    p.l.iter().copied().filter(|x| matches!(slot(*x), Slot::Region(_))).collect()
}
/// Is it an associated type, as it is written?
fn item_of(g: &G, t: Ty) -> bool {
    mods(t) == 0 && matches!(g.tys[t.base()], Tk::Proj(..))
}
/// The lists of parameters and the `where`s that say what fn `fun`, whose parameters end at `end`, asks for, and those
/// of its trait. Those of an impl are in its header.
fn heads(g: &G, fun: &Func, end: u32) -> ([u32; 2], [u32; 2]) {
    let mine = if fun.gt != 0 { fun.gt } else { own_list(g, fun.sig) };
    let of_trait = fun.of_trait().map_or([0, 0], |tr| {
        let x = &g.traits[tr];
        [x.lt.max(x.gt & !GC), g.find_where(x.tok)]
    });
    ([mine & !GC, g.find_where(end + 1)], of_trait)
}
/// A signature of a trait against one of an impl: what stands for the lifetimes and types of the trait there.
struct Renamed {
    /// Those of the trait and of its fn, and what each is in the impl's.
    lifes: Vec<(u32, Life)>,
    types: Vec<Ty>,
    /// The trait, as the impl's header names it, and as it names itself.
    mine: OwnTrait,
    theirs: OwnTrait,
}
struct OwnTrait {
    tr: TraitId,
    lifes: Vec<Life>,
    /// How many types it is given beside `Self`.
    types: u32,
}
impl Renamed {
    fn life(&self, x: Life) -> Life {
        match x {
            Life::Named(n) => self.lifes.iter().find(|y| y.0 == n).map_or(x, |y| y.1),
            _ => x,
        }
    }
    /// Does the tree `a` of the impl say what `b` does in the trait?
    fn tree(&self, g: &G, a: &Tree, b: &Tree) -> bool {
        let (x, y) = match (a.node(), b.node()) {
            (Some(Node::Type { of: x, .. }), Some(Node::Type { of: y, .. })) => (x, y),
            (x, y) => return x == y,
        };
        let ty = |t: Ty| if g.hasp(t) { g.subst(t, &self.types) } else { t };
        let same = match (x, y) {
            (Of::Item { it: x, args }, Of::Item { it: y, args: theirs }) => {
                if x != y || args != ty(theirs) {
                    return false;
                }
                // `Self::Item`, or `<Self as Tr<'a, X>>::Item` with what the header gives `Tr`.
                if self.of_self(g, a, &self.mine) && self.of_self(g, b, &self.theirs) {
                    return true;
                }
                true
            }
            (Of::Alias { it: x, args }, Of::Alias { it: y, args: theirs }) => x == y && args == ty(theirs),
            _ => x == y,
        };
        let ((lifes, types), (their_lifes, their_types)) = (a.parts(), b.parts());
        same && lifes.len() == their_lifes.len()
            && types.len() == their_types.len()
            && a.lasts() == b.lasts().map(|x| self.life(x))
            && lifes.iter().zip(their_lifes).all(|(x, y)| *x == self.life(y))
            && types.iter().zip(&their_types).all(|(x, y)| self.tree(g, x, y))
    }
    /// Is it an associated type of `Self` by its trait `own`, whether that is written or not?
    fn of_self(&self, g: &G, x: &Tree, own: &OwnTrait) -> bool {
        let Some(Node::Type { of: Of::Item { it, .. }, .. }) = x.node() else {
            return false;
        };
        let (lifes, types) = x.parts();
        let me = |x: &Tree| matches!(x.node(), Some(Node::Type { of: Of::This, .. }));
        g.trait_of(it) == own.tr
            && g.own_life_count(it) == 0
            && g.atys[it].np == 0
            && (lifes.is_empty() && types.is_empty()
                || lifes == own.lifes && types.len() == 1 && own.types == 0 && me(&types[0]))
    }
    fn whose(&self, g: &G, a: &Whose, b: &Whose) -> bool {
        let trees = match (&a.tree, &b.tree) {
            (None, None) => true,
            (Some(a), Some(b)) => self.tree(g, a, b),
            _ => false,
        };
        trees && a.names == b.names && a.ty == g.subst(b.ty, &self.types)
    }
    fn demand(&self, g: &G, a: &Demand, b: &Demand) -> bool {
        match (a, b) {
            (Demand::Outlives { long: a, short: x }, Demand::Outlives { long: b, short: y }) => {
                *a == self.life(*b) && *x == self.life(*y)
            }
            (Demand::Lasts { whose: a, life: x }, Demand::Lasts { whose: b, life: y }) => {
                *x == self.life(*y) && self.whose(g, a, b)
            }
            (Demand::Is(a), Demand::Is(b)) => {
                a.tr == b.tr
                    && a.calls == b.calls
                    && self.whose(g, &a.whose, &b.whose)
                    && a.args == g.subst(b.args, &self.types)
                    && a.items.len() == b.items.len()
                    && a.items
                        .iter()
                        .zip(&b.items)
                        .all(|(x, y)| x.0 == y.0 && x.1 == g.subst(y.1, &self.types))
                    && self.tree(g, &a.tree, &b.tree)
            }
            _ => false,
        }
    }
}
/// The header of a trait in its own terms: its lifetimes have the first numbers, `Self` is its first parameter.
#[derive(Default)]
pub struct TraitLaid {
    said: Said,
    /// What it asks of `Self`.
    pub(super) supers: Rc<Vec<Ask>>,
}
/// What is written at one place: in the header of a trait, in a body, as the type of a constant.
impl Fx<'_> {
    /// `T: 'a` as the lists of trait `tr` say it, its supertraits and its `where`.
    pub(super) fn lasting_params(&mut self, tr: TraitId) -> Vec<(Ty, u32)> {
        self.trait_laid(tr).said.types.clone()
    }
    pub(super) fn known_supers(&mut self, tr: TraitId) -> Rc<Vec<Ask>> {
        self.trait_laid(tr).supers.clone()
    }
    fn trait_laid(&mut self, tr: TraitId) -> Rc<TraitLaid> {
        if let Some(x) = self.tl.known.traits_laid.get(&tr) {
            return x.clone();
        }
        // One that is being laid out needs nothing of itself.
        self.tl.known.traits_laid.insert(tr, Rc::default());
        let laid = self.read_in(self.g.traits[tr].module, |fx| fx.lay_out_trait(tr));
        let r = Rc::new(self.or_gap(laid, || String::new()).unwrap_or_default());
        self.tl.known.traits_laid.insert(tr, r.clone());
        r
    }
    /// What was laid out, or None and the reason why not, which makes the body undecided.
    fn or_gap<R>(&mut self, laid: Option<Result<R, Gap>>, of: impl FnOnce() -> String) -> Option<R> {
        match laid.unwrap_or(Err("an error in it")) {
            Ok(r) => Some(r),
            Err(gap) => {
                self.not_laid(format!("{}{gap}", of()));
                None
            }
        }
    }
    fn lay_out_trait(&mut self, tr: TraitId) -> Result<TraitLaid, Gap> {
        let g = self.g;
        let x = &g.traits[tr];
        self.enter_trait(tr, x);
        let demands = self.demands_by(|fx| {
            fx.read_demands(&[x.lt.max(x.gt & !GC)]);
            if matches!(g.tok(x.tok), k::COLON | k::EQ) {
                fx.demands_of(t::PARAM0, x.tok + 1);
            }
            fx.read_demands(&[g.find_where(x.tok)]);
        });
        let demands = demands.ok_or("the header of a trait not read")?;
        self.start_record(&[], None);
        let (mut w, lifes) = self.in_trait(tr);
        let mut said = self.lay_demands(&demands, &Scope::of(lifes), &mut w)?;
        let around: Vec<Ask> = w.of.iter().cloned().collect();
        self.fill_said(&mut said, &around);
        said.outlives.append(&mut w.among);
        let supers = said.asks.iter().filter(|a| a.who == t::PARAM0 && a.own.is_empty());
        Ok(TraitLaid { supers: Rc::new(supers.cloned().collect()), said })
    }
    /// The demands that `f` reads.
    fn demands_by(&mut self, f: impl FnOnce(&mut Self)) -> Option<Vec<Demand>> {
        let mut demands = None;
        self.trees_of(false, |fx| {
            fx.trees.demands = Some(vec![]);
            f(fx);
            demands = fx.trees.demands.take();
            Some(())
        })?;
        demands
    }
    /// Reads the bounds from `q` on as those of `whose`.
    fn demands_of(&mut self, whose: Ty, q: u32) {
        (self.p, self.half, self.halfo) = (q, false, false);
        self.whose_param(whose);
        self.bound_list(whose, &mut vec![]);
    }
    fn in_trait(&mut self, tr: TraitId) -> (Laying, Vec<Region>) {
        let g = self.g;
        let mut w = Laying::new(None, t::PARAM0);
        let mut lifes = vec![];
        if g.traits[tr].lt != 0 {
            w.number(own_lifes(g, g.traits[tr].lt).into_iter().map(Life::Named), &mut lifes);
        }
        let names = Sig { names: names_of(&lifes), ..Default::default() };
        w.of = Some(self.own_trait(tr, &names));
        (w, lifes)
    }
    /// What a trait says of its associated type `it` itself, as `type Iter: Iterator<Item = &'a K>`: in terms of the
    /// lifetimes of the trait, behind which come those of the item.
    pub(super) fn known_item(&mut self, it: ATyId) -> Option<Rc<Vec<Ask>>> {
        if let Some(x) = self.tl.known.items.get(&it) {
            return x.clone();
        }
        let g = self.g;
        self.tl.known.items.insert(it, None);
        let r = if g.tok(g.atys[it].tok) == k::COLON {
            let laid = self.read_in(g.traits[g.trait_of(it)].module, |fx| fx.lay_out_item(it));
            self.or_gap(laid, String::new).map(Rc::new)
        } else {
            None
        };
        self.tl.known.items.insert(it, r.clone());
        r
    }
    fn lay_out_item(&mut self, it: ATyId) -> Result<Vec<Ask>, Gap> {
        let g = self.g;
        let (a, tr) = (&g.atys[it], g.trait_of(it));
        self.enter_trait(tr, &g.traits[tr]);
        if a.gt & !GC != 0 {
            g.generics(a.gt & !GC, |name, at| {
                let t = Ty::param(self.psc.len() as u32);
                let is = if g.tok(at - 1) == kw(s::CONST) {
                    self.cpar_ty(at)
                } else {
                    cgen::NO_CONST
                };
                self.psc.push((name, t, is));
            });
            self.gat = a.gt & !GC;
        }
        let itself = self.item_itself(it);
        let demands = self.demands_by(|fx| fx.demands_of(itself, a.tok + 1));
        let demands = demands.ok_or("the bounds of an associated type not read")?;
        self.start_record(&[], None);
        let (mut w, mut lifes) = self.in_trait(tr);
        let list = g.own_life_list(it);
        if list != 0 {
            w.number(own_lifes(g, list).into_iter().map(Life::Named), &mut lifes);
        }
        // Its own lifetimes, then those of its trait, as in `Slots`.
        let around = g.lifes_of(g.traits[tr].lt).len() as u32;
        let own = around + 1..=around + g.own_life_count(it);
        w.item = Some((itself, own.chain(1..=around).collect()));
        let mut said = self.lay_demands(&demands, &Scope::of(lifes), &mut w)?;
        let mut around = self.trait_laid(tr).said.asks.clone();
        around.extend(w.of.take());
        self.fill_said(&mut said, &around);
        Ok(said.asks)
    }
    /// The associated type whose bounds are laid out, which has no text in them.
    fn lay_item_itself(&mut self, w: &Laying, out: &mut Pat) {
        let Some((t, own)) = &w.item else { return };
        let at = out.l.len();
        self.unknown(*t, &mut out.l, &mut out.tys);
        let mut own = own.iter();
        for x in out.l[at..].iter_mut().filter(|x| **x == UNKNOWN) {
            *x = own.next().copied().unwrap_or(UNKNOWN);
        }
    }
    /// The associated type `it` as its trait sees it: `<Self as Tr<T>>::Item<U>`. What `known_item` says is of that, or
    /// of what is in it, as in `type Item: Iterator<Item: Copy>`.
    pub(super) fn item_itself(&mut self, it: ATyId) -> Ty {
        let g = self.g;
        let tr = g.trait_of(it);
        let mut args = self.identity(tr);
        if g.atys[it].np != 0 {
            let first = g.traits[tr].np;
            let own: Vec<Ty> = (first..first + g.atys[it].np).map(Ty::param).collect();
            let own = g.intern_tuple(&own);
            args = g.intern_tuple(&[args, own]);
        }
        g.intern(Tk::Proj(it, args))
    }
    /// The default of parameter `i` of trait `tr`, of which `Self` is none.
    pub(super) fn known_default_of_trait(&mut self, tr: TraitId, i: u32) -> Option<Rc<Pat>> {
        if let Some(x) = self.tl.known.defaults_of_traits.get(&(tr, i)) {
            return x.clone();
        }
        self.tl.known.defaults_of_traits.insert((tr, i), None);
        let at = self.default_at(self.g.traits[tr].gt, i);
        let r = at.and_then(|q| self.type_in_trait(tr, q));
        self.tl.known.defaults_of_traits.insert((tr, i), r.clone());
        r
    }
    /// The same for `type Item = &'a Self::Of;` in a trait.
    pub(super) fn known_default_of_item(&mut self, it: ATyId) -> Option<Rc<Pat>> {
        let g = self.g;
        let (mut q, mut deep) = (g.atys[it].tok, 0);
        while deep > 0 || g.tok(q) != k::EQ {
            match g.tok(q) {
                k::LT => deep += 1,
                k::SHL => deep += 2,
                k::GT => deep -= 1,
                k::SHR => deep -= 2,
                k::SEMI | k::EOF => return None,
                _ => {}
            }
            q += 1;
        }
        self.type_in_trait(g.trait_of(it), q + 1)
    }
    fn type_in_trait(&mut self, tr: TraitId, q: u32) -> Option<Rc<Pat>> {
        let g = self.g;
        let laid = self.read_in(g.traits[tr].module, |fx| {
            fx.enter_trait(tr, &g.traits[tr]);
            let (ty, tree) = fx.tree_at(q).ok_or("a default in a trait not read")?;
            fx.start_record(&[], None);
            let (mut w, lifes) = fx.in_trait(tr);
            let mut p = Pat::default();
            fx.lay(ty, &tree, &Scope::of(lifes), STATIC, &mut w, &mut p)?;
            Ok(p)
        });
        self.or_gap(laid, String::new).map(Rc::new)
    }
    /// The type of constant `c`, as the result of a fn that takes only the `Self` of its impl.
    pub(super) fn known_const(&mut self, c: ConstId) -> Option<Rc<Sig>> {
        if let Some(x) = self.tl.known.consts.get(&c) {
            return x.clone();
        }
        let k = self.g.consts[c].clone();
        let has_type = k.tok != 0 && self.g.tok(k.tok) == k::COLON;
        let im = if k.home.as_trait().is_some() {
            None
        } else {
            self.g.impl_of_const(c)
        };
        let r = if has_type && (im.is_some() || k.home.as_trait().is_some()) {
            let laid = self.read_in(k.module, |fx| fx.lay_out_const(&k, im));
            self.or_gap(laid, String::new).map(Rc::new)
        } else {
            None
        };
        self.tl.known.consts.insert(c, r.clone());
        r
    }
    fn lay_out_const(&mut self, k: &Konst, im: Option<usize>) -> Result<Sig, Gap> {
        let around = match im {
            Some(i) => Some(self.header_laid(i).ok_or("header not laid out")?),
            None => None,
        };
        self.enter_const(k);
        (self.inbody, self.kb) = (false, (k.b0, k.nb));
        let (ty, tree) = self.tree_at(k.tok + 1).ok_or("the type of a constant not read")?;
        self.start_record(&[], im);
        let mut r = Sig::default();
        let (mut w, lifes) = if let Some(x) = &around {
            let mut w = Laying::new(im, k.self_ty);
            (w.n, w.this, w.of) = (x.n, Some((x.header.clone(), x.lifes.clone())), x.of.clone());
            self.slo.rec.as_mut().unwrap().items.clone_from(&x.items);
            (r.me, r.of_impl) = (Some(x.me.clone()), x.of.clone());
            r.params.push(x.me.clone());
            for said in [&x.said, &x.implied] {
                r.outlives.extend_from_slice(&said.outlives);
                r.types.extend_from_slice(&said.types);
            }
            (w, x.lifes.clone())
        } else {
            let tr = k.home.expect_trait();
            let said = self.trait_laid(tr);
            (r.outlives, r.types) = (said.said.outlives.clone(), said.said.types.clone());
            let (w, lifes) = self.in_trait(tr);
            r.asks.extend(w.of.clone());
            (w, lifes)
        };
        // What is left out in the type of a constant is `'static`.
        w.result = Some(Some(STATIC));
        r.names = names_of(&lifes);
        self.lay(ty, &tree, &Scope::of(lifes), STATIC, &mut w, &mut r.ret)?;
        r.n = w.n + 1;
        Ok(r)
    }
    /// The associated types that impl number `i` gives, with what holds in its header.
    pub(super) fn items_laid(&mut self, i: usize) -> Option<ItemsLaid> {
        let x = self.header_laid(i)?;
        let mut r = ItemsLaid { me: x.me.clone(), of: x.of.clone(), items: vec![] };
        for item in &x.header.items {
            let laid = self.in_impl(i, |fx| {
                fx.start_record(&[], Some(i));
                fx.slo.rec.as_mut().unwrap().items.clone_from(&x.items);
                let mut w = Laying::new(Some(i), x.header.me);
                w.n = x.n;
                (w.this, w.of) = (Some((x.header.clone(), x.lifes.clone())), x.of.clone());
                let mut lifes = x.lifes.clone();
                w.number(item.names.iter().map(|n| Life::Named(*n)), &mut lifes);
                let own = lifes[x.lifes.len()..].iter().map(|r| r.is).collect();
                let scope = Scope::of(lifes);
                let mut said = fx.lay_demands(&item.demands, &scope, &mut w)?;
                let mut p = Pat::default();
                fx.lay(item.ty, &item.tree, &scope, STATIC, &mut w, &mut p)?;
                said.add(x.said.clone());
                said.add(x.implied.clone());
                Ok(ItemLaid {
                    name: item.name,
                    at: item.at,
                    ty: item.ty,
                    p,
                    own,
                    n: w.n + 1,
                    outlives: said.outlives,
                    types: said.types,
                })
            });
            r.items.extend(self.or_gap(laid, String::new));
        }
        Some(r)
    }
    /// What alias `a` stands for, in terms of its lifetimes and types, and the names of the lifetimes with their
    /// numbers.
    pub(super) fn known_alias(&mut self, a: AliasId) -> Option<Rc<(Pat, Vec<(u32, u32)>)>> {
        if let Some(x) = self.tl.known.aliases.get(&a) {
            return x.clone();
        }
        let x = self.g.aliases[a];
        let names = if x.lt == 0 { vec![] } else { own_lifes(self.g, x.lt) };
        let p = self.type_in_alias(a, x.tok);
        let r = p.map(|p| Rc::new((p, names.into_iter().zip(0..).collect())));
        self.tl.known.aliases.insert(a, r.clone());
        r
    }
    pub(super) fn type_in_alias(&mut self, a: AliasId, q: u32) -> Option<Pat> {
        let g = self.g;
        let x = g.aliases[a];
        let laid = self.read_in(x.module, |fx| {
            fx.reset();
            (fx.module, fx.pl) = (x.module, x.gt);
            let end = if x.gt != 0 { g.skip_angles(x.gt & !GC) } else { 0 };
            // `T::Residual` in it is found by the bounds on its parameters.
            fx.wh = if g.tok(end) == kw(s::WHERE) { end } else { 0 };
            fx.generics(x.gt & !GC, 0, false);
            let (ty, tree) = fx.tree_at(q).ok_or("an alias not read")?;
            fx.start_record(&[], None);
            let mut w = Laying::new(None, t::UNIT);
            let mut lifes = vec![];
            if x.lt != 0 {
                w.number(own_lifes(g, x.lt).into_iter().map(Life::Named), &mut lifes);
            }
            let mut p = Pat::default();
            fx.lay(ty, &tree, &Scope::of(lifes), STATIC, &mut w, &mut p)?;
            Ok(p)
        });
        self.or_gap(laid, String::new)
    }
    /// The type at `q` and its tree.
    fn tree_at(&mut self, q: u32) -> Option<(Ty, Tree)> {
        (self.p, self.half, self.halfo) = (q, false, false);
        let mut ty = t::UNIT;
        let mut l = self.trees_of(false, |fx| {
            ty = fx.ty_unsized();
            Some(())
        })?;
        Some((ty, l.pop()?))
    }
    /// The bounds of the `impl Trait` numbered `it`, which is `ITSELF` in them, in the result of fn `f` with this
    /// signature, that are on traits which are given something.
    pub(super) fn asks_at(&mut self, it: ATyId, f: FnId, sig: &Sig) -> Vec<Ask> {
        let (g, fun) = (self.g, &self.g.fns[f]);
        let start = g.atys[it].tok;
        let laid = self.read_in(fun.module, |fx| {
            fx.enter_fn(fun);
            let mut hidden = vec![];
            (fx.p, fx.half, fx.halfo) = (start, false, false);
            fx.trees_of(false, |fx| {
                (fx.trees.gives, fx.trees.demands) = (true, Some(vec![]));
                fx.ty_unsized();
                hidden = std::mem::take(&mut fx.trees.hidden);
                Some(())
            })
            .ok_or("the bounds of an `impl Trait` not read")?;
            let (mut w, lifes) = fx.in_sig(fun.imp.checked_sub(1).map(|i| i as usize), fun.self_ty, sig);
            w.result = Some(sig.left_out.map(|x| match x {
                Input::Own(n) => n + 1,
                _ => STATIC,
            }));
            let scope = Scope::of(lifes);
            let mut l = vec![];
            for x in hidden.iter().flat_map(|x| &x.demands) {
                if let Demand::Is(is) = x {
                    l.extend(fx.lay_is(is, &scope, &mut w)?.0);
                }
            }
            // `impl Tr<Item = impl Up>`: the tree does not say which one the inner is.
            for (item, ty) in g.item_types(it) {
                let named = l.iter_mut().filter(|a| a.who == ITSELF).flat_map(|a| &mut a.items);
                for (_, p) in named.filter(|x| x.0 == g.atys[item].name && x.1.l.len() != fx.entries(ty)) {
                    *p = Pat::default();
                    fx.unknown(ty, &mut p.l, &mut p.tys);
                }
            }
            Ok(l)
        });
        self.or_gap(laid, String::new).unwrap_or_default()
    }
    /// Where the lifetimes of the signature `sig` have their numbers.
    fn in_sig(&mut self, im: Option<usize>, me: Ty, sig: &Sig) -> (Laying, Vec<Region>) {
        self.start_record(&[], im);
        let mut w = Laying::new(im, me);
        (w.n, w.itself) = (sig.n - 1, sig.me.clone());
        let lifes = sig.names.iter().map(|n| Region { life: Life::Named(n.0), is: n.1 }).collect();
        (w, lifes)
    }
    /// What `f` lays out of the text at `q` in the body of a fn with these lifetimes. The cursor stays.
    fn laid_in_body<R>(
        &mut self,
        q: u32,
        sig: &Sig,
        f: impl FnOnce(&mut Self, Option<usize>) -> Result<R, Gap>,
    ) -> Option<R> {
        let was = (self.p, self.marking, self.module, self.half, self.halfo);
        let slots = std::mem::take(&mut self.slo);
        let trees = std::mem::take(&mut self.trees);
        (self.module, self.marking) = (self.module_at(q), false);
        let im = self.cur.and_then(|f| (self.g.fns[f].imp as usize).checked_sub(1));
        let laid = guard(|| f(self, im));
        let laid = self.heard(laid);
        (self.p, self.marking, self.module, self.half, self.halfo) = was;
        (self.slo, self.trees) = (slots, trees);
        let _ = sig;
        self.or_gap(laid, String::new)
    }
    /// The type at `q` in the body of a fn with these lifetimes.
    /// `own`: one that is left out gets a number of its own, behind those of the fn.
    pub(super) fn known_at(&mut self, q: u32, sig: &Sig, own: bool) -> Option<Pat> {
        self.known_type_at(q, sig, own).map(|x| x.1)
    }
    /// The same, and the type itself.
    pub(super) fn known_type_at(&mut self, q: u32, sig: &Sig, own: bool) -> Option<(Ty, Pat)> {
        self.laid_in_body(q, sig, |fx, im| {
            let (ty, tree) = fx.tree_at(q).ok_or("a type in a body not read")?;
            let (mut w, lifes) = fx.in_sig(im, fx.self_ty, sig);
            (w.result, w.unsaid) = (if own { None } else { Some(None) }, UNKNOWN);
            let mut p = Pat::default();
            fx.lay(ty, &tree, &Scope::of(lifes), UNKNOWN, &mut w, &mut p)?;
            Ok((ty, p))
        })
    }
    /// The trait at `q` in the body of a fn with these lifetimes, and what it is given.
    pub(super) fn known_ask(&mut self, q: u32, sig: &Sig) -> Option<Ask> {
        let whose = Whose { ty: t::UNIT, tree: None, names: vec![] };
        self.laid_in_body(q, sig, |fx, im| {
            let mut is = None;
            (fx.p, fx.half, fx.halfo) = (q, false, false);
            fx.trees_of(false, |fx| {
                is = Some(fx.demand_trait(&whose, q).1);
                Some(())
            })
            .ok_or("a trait in a body not read")?;
            let (mut w, lifes) = fx.in_sig(im, fx.self_ty, sig);
            (w.result, w.unsaid) = (Some(None), UNKNOWN);
            let (ask, _) = fx.lay_is(&is.unwrap(), &Scope::of(lifes), &mut w)?;
            Ok(ask.map(|a| Ask { who: Ty::NONE, ..a }))
        })
        .flatten()
    }
}
pub(super) struct ItemsLaid {
    pub me: Pat,
    pub of: Option<Ask>,
    pub items: Vec<ItemLaid>,
}
/// `type Item<'a> = ..` of an impl, laid out by itself: its own lifetimes have the numbers behind those of the header.
pub(super) struct ItemLaid {
    pub name: u32,
    /// Where the type begins.
    pub at: u32,
    pub ty: Ty,
    pub p: Pat,
    pub own: Vec<u32>,
    pub n: u32,
    pub outlives: Vec<(u32, u32)>,
    pub types: Vec<(Ty, u32)>,
}
fn names_of(lifes: &[Region]) -> Vec<(u32, u32)> {
    let named = lifes.iter().filter_map(|r| match r.life {
        Life::Named(name) => Some((name, r.is)),
        _ => None,
    });
    named.collect()
}
