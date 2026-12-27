//! What the text of a type says of lifetimes, written down as the type is read: see
//! docs/research/borrowck-lifetimes.md. A type itself knows nothing of its lifetimes. Beside it stands a tree in the
//! form of the text: an alias, `Self` and an associated type stay what is written there, and what they are is put in
//! later.
use super::*;
use std::rc::Rc;

/// A lifetime as it is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Life {
    Static,
    /// The name, which the item or a `for<..>` around it declares.
    Named(u32),
    /// Left out, or `'_`.
    LeftOut,
    /// The one of this number that the header of an impl leaves out.
    Header(u32),
    /// Named by the `for<..>` of an object around it. A pointer has the names of its own itself.
    OfObject,
}
impl Life {
    pub(super) fn called(name: u32) -> Self {
        match name {
            s::STATIC => Life::Static,
            s::UNDERSCORE => Life::LeftOut,
            _ => Life::Named(name),
        }
    }
}
/// One node of a tree; a type is followed by what is in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Node {
    /// A type in which no lifetime can stand.
    Nothing,
    /// A type; it has so many nodes, itself included.
    Type {
        of: Of,
        nodes: u32,
    },
    Life(Life),
    /// `+ 'a` of an object.
    Lasts(Life),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Of {
    /// A reference, tuple, slice, struct ..: in the order of the text.
    Parts,
    This,
    /// `(T)`: the one type in the brackets.
    Same,
    /// That number of the parameters of an alias.
    Param(u32),
    /// An alias, and the types that it is given.
    Alias {
        it: AliasId,
        args: Ty,
    },
    /// An associated type, and what its trait is given, as in `Tk::Proj`.
    Item {
        it: ATyId,
        args: Ty,
    },
    Object,
    Pointer,
    /// `Name<'a> = T` in the list of a trait: its own, and the type.
    Bind(u32),
    Hidden,
}
/// The tree of one type among the nodes of an item.
#[derive(Clone)]
pub(super) struct Tree {
    pub(super) nodes: Rc<[Node]>,
    pub(super) from: usize,
}
impl Tree {
    /// Of a type of which nothing is written.
    pub(super) fn nothing() -> Self {
        Tree { nodes: Rc::new([Node::Nothing]), from: 0 }
    }
    pub(super) fn node(&self) -> Option<Node> {
        self.nodes.get(self.from).copied()
    }
    /// What stands behind it.
    pub(super) fn next(&self) -> Tree {
        let n = match self.node() {
            Some(Node::Type { nodes, .. }) => nodes as usize,
            _ => 1,
        };
        Tree { nodes: self.nodes.clone(), from: self.from + n }
    }
    pub(super) fn all(&self) -> &[Node] {
        &self.nodes[self.from..self.next().from]
    }
    /// Its nodes, behind those in `to`.
    fn copy(&self, to: &mut Vec<Node>) {
        to.extend_from_slice(self.all());
    }
    /// Is there a type like that in it?
    pub(super) fn names(&self, f: impl Fn(Of) -> bool) -> bool {
        self.all().iter().any(|x| matches!(x, Node::Type { of, .. } if f(*of)))
    }
    /// The lifetime of an object that says so.
    pub(super) fn lasts(&self) -> Option<Life> {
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
    pub(super) fn parts(&self) -> (Vec<Life>, Vec<Tree>) {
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
/// What is bound by a demand.
#[derive(Clone)]
pub(super) struct Whose {
    pub ty: Ty,
    /// None for a parameter that is only named.
    pub tree: Option<Tree>,
    /// The names of the `for<..>` before it.
    pub names: Vec<u32>,
}
/// A bound in a list or behind a `where`.
pub(super) enum Demand {
    /// `'a: 'b`
    Outlives { long: Life, short: Life },
    /// `T: 'a`
    Lasts { whose: Whose, life: Life },
    /// `T: Tr<'a, X, Item = Y>`
    Is(Is),
}
pub(super) struct Is {
    /// Its names are those of the `for<..>` before the trait, too.
    pub whose: Whose,
    pub tr: TraitId,
    /// As in `Bound`.
    pub args: Ty,
    /// What the trait is given.
    pub tree: Tree,
    /// Is that `(A, B) -> C`?
    pub calls: bool,
    /// The associated types that it names with an `=`, and what they are.
    pub items: Vec<(ATyId, Ty)>,
}
/// An `impl Trait` in a result: where it is, its bounds, and the lifetimes of its `use<..>`.
pub(super) struct Hidden {
    pub start: u32,
    pub demands: Vec<Demand>,
    pub uses: Option<Vec<Life>>,
}
/// The trees that are being read.
#[derive(Default)]
pub struct Writer {
    pub on: bool,
    /// `on` is off as what an associated type is gets looked up, but its own arguments are written.
    pub wanted: bool,
    /// Does a parameter have a node, as in an alias?
    pub params: bool,
    /// Only the trees are read: the types are known.
    pub alone: bool,
    pub nodes: Vec<Node>,
    /// The bounds, if these are wanted.
    pub(super) demands: Option<Vec<Demand>>,
    /// The result of a fn is read, where `impl Trait` is no parameter.
    pub(super) gives: bool,
    pub(super) hidden: Vec<Hidden>,
    /// The bounds of one of these are read.
    pub(super) hiding: bool,
    /// Whose bounds are read next.
    pub(super) whose: Option<Whose>,
    /// The trait that was read last is given `(A, B) -> C`.
    pub(super) calls: bool,
    /// Does the type that is read have a node that says something? And what it is.
    lively: bool,
    of: Option<Of>,
}
/// Whether trees were written before something else is read.
#[derive(Clone, Copy)]
pub struct Hushed {
    pub on: bool,
    pub wanted: bool,
}
/// Where a node began, and what is known of the one around it.
pub struct Begun {
    at: usize,
    lively: bool,
    of: Option<Of>,
}
impl Writer {
    /// What is read next says nothing: a default, or a bound that is looked up.
    pub fn hush(&mut self) -> Hushed {
        Hushed { on: std::mem::take(&mut self.on), wanted: std::mem::take(&mut self.wanted) }
    }
    pub fn go_on(&mut self, was: Hushed) {
        (self.on, self.wanted) = (was.on, was.wanted);
    }
    pub fn begin(&mut self) -> Begun {
        self.nodes.push(Node::Nothing);
        Begun {
            at: self.nodes.len() - 1,
            lively: std::mem::take(&mut self.lively),
            of: self.of.take(),
        }
    }
    /// A constant in a list of arguments has a node, so that the others are in their places.
    pub fn constant(&mut self) {
        if self.on {
            self.nodes.push(Node::Nothing);
        }
    }
    pub fn end(&mut self, b: Begun) {
        if self.lively {
            let nodes = (self.nodes.len() - b.at) as u32;
            self.nodes[b.at] = Node::Type { of: self.of.take().unwrap_or(Of::Parts), nodes };
        } else {
            self.nodes.truncate(b.at + 1);
            self.lively = b.lively;
        }
        self.of = b.of;
    }
    pub fn writing(params: bool) -> Self {
        Writer { on: true, params, alone: true, ..Default::default() }
    }
    #[inline]
    pub fn life(&mut self, x: Life) {
        self.nodes.push(Node::Life(x));
        self.lively = true;
    }
    /// The lifetime that was read last is that of the object.
    pub fn lasts(&mut self) {
        if let Some(x @ Node::Life(_)) = self.nodes.last_mut() {
            if let Node::Life(life) = *x {
                *x = Node::Lasts(life);
            }
        }
    }
    /// The nodes from `from` on are those of an object's trait behind the `for<..>` at `q`, if one is there.
    pub(super) fn bound_by_object(&mut self, g: &G, q: u32, from: usize) {
        if g.tok(q) != kw(s::FOR) {
            return;
        }
        let names = lifetimes::own_lifes(g, q + 1);
        for x in &mut self.nodes[from..] {
            if let Node::Life(life) | Node::Lasts(life) = x {
                if matches!(life, Life::Named(name) if names.contains(name)) {
                    *life = Life::OfObject;
                }
            }
        }
    }
    /// The type is only what stands in brackets: without lifetimes that says nothing.
    pub fn same(&mut self) {
        self.of = Some(Of::Same);
    }
    #[inline]
    pub fn is(&mut self, of: Of) {
        self.of = Some(of);
        self.lively = true;
    }
}
impl Fx<'_> {
    /// The type at the cursor, with its tree.
    #[inline(never)]
    pub(super) fn ty_said(&mut self) -> Ty {
        self.a_node(|fx| if fx.marking { fx.ty_marked() } else { fx.ty_unsized1() })
    }
    /// What `f` reads is one type.
    pub(super) fn a_node(&mut self, f: impl FnOnce(&mut Self) -> Ty) -> Ty {
        let begun = self.trees.begin();
        let r = f(self);
        self.trees.end(begun);
        r
    }
    /// What a macro writes, or `$t`, is a type of its own in this one.
    pub(super) fn mac_ty_said(&mut self) -> Ty {
        let r = self.mac_ty();
        if self.trees.on {
            self.trees.same();
        }
        r
    }
    /// The same with a tree of its own.
    fn a_tree(&mut self, f: impl FnOnce(&mut Self) -> Ty) -> Tree {
        let around = std::mem::take(&mut self.trees.nodes);
        self.a_node(f);
        Tree { nodes: std::mem::replace(&mut self.trees.nodes, around).into(), from: 0 }
    }
    /// The names of the `for<..>` that may be at `q`.
    fn for_names(&self, q: u32) -> Vec<u32> {
        if self.g.tok(q) == kw(s::FOR) {
            lifetimes::own_lifes(self.g, q + 1)
        } else {
            vec![]
        }
    }
    /// `'a: 'b + 'c` from `q` to the cursor.
    pub(super) fn demands_of_life(&mut self, q: u32) {
        let g = self.g;
        let Some(l) = &mut self.trees.demands else { return };
        let mut lifes = (q..self.p)
            .map(|q| g.tok(q))
            .filter(|t| t.kind() == k::LIFE)
            .map(|t| Life::called(t.payload()));
        let Some(long) = lifes.next() else { return };
        l.extend(lifes.map(|short| Demand::Outlives { long, short }));
    }
    /// The type before the `:` of a `where`, `for<..>` included. The bounds behind it are told of it.
    pub(super) fn whose_bounds(&mut self, q: u32) -> Ty {
        if self.trees.demands.is_none() {
            return self.ty_unsized();
        }
        let mut ty = t::UNIT;
        let around = std::mem::take(&mut self.trees.nodes);
        self.a_node(|fx| {
            ty = fx.ty_unsized();
            fx.trees.is(Of::Same);
            ty
        });
        let nodes = std::mem::replace(&mut self.trees.nodes, around);
        let tree = Some(Tree { nodes: nodes.into(), from: 0 });
        self.trees.whose = Some(Whose { ty, tree, names: self.for_names(q) });
        ty
    }
    /// The bounds behind the cursor are those of parameter `ty`.
    pub(super) fn whose_param(&mut self, ty: Ty) {
        if self.trees.demands.is_some() {
            self.trees.whose = Some(Whose { ty, tree: None, names: vec![] });
        }
    }
    /// `ty: 'static` of a constant.
    pub(super) fn demand_of_constant(&mut self, ty: Ty) {
        if let Some(l) = &mut self.trees.demands {
            l.push(Demand::Lasts { whose: Whose { ty, tree: None, names: vec![] }, life: Life::Static });
        }
    }
    /// `whose: 'a`, where the lifetime was read last.
    pub(super) fn demand_lasts(&mut self, whose: &Whose) {
        if let (Some(Node::Life(life)), Some(l)) = (self.trees.nodes.pop(), &mut self.trees.demands) {
            l.push(Demand::Lasts { whose: whose.clone(), life });
        }
    }
    /// The trait at the cursor, asked of `whose`; the `for<..>` before it is at `q`.
    pub(super) fn demand_trait(&mut self, whose: &Whose, q: u32) -> (Bound, Is) {
        let mut b = None;
        let tree = self.a_tree(|fx| {
            b = Some(fx.trait_ref(whose.ty));
            fx.trees.is(Of::Parts);
            t::UNIT
        });
        let b = b.unwrap();
        let mut whose = whose.clone();
        whose.names.extend(self.for_names(q));
        let calls = self.trees.calls;
        (b, Is { whose, tr: b.tr.expect_trait(), args: b.args, tree, calls, items: vec![] })
    }
    /// The bounds that are read next are those of the associated type `it` with the arguments `args`, which is `ty`:
    /// bind number `i` in the list of the trait of `is`.
    pub(super) fn whose_item(&mut self, is: &Is, i: usize, it: ATyId, args: Ty, ty: Ty) {
        let mut nodes = vec![Node::Nothing];
        match &is.whose.tree {
            Some(tree) => tree.copy(&mut nodes),
            None => nodes.push(Node::Nothing),
        }
        let binds = |x: &Tree| matches!(x.node(), Some(Node::Type { of: Of::Bind(_), .. }));
        let (lifes, types) = is.tree.parts();
        nodes.extend(lifes.into_iter().map(Node::Life));
        types.iter().filter(|x| !binds(x)).for_each(|x| x.copy(&mut nodes));
        if let Some(bind) = types.iter().filter(|x| binds(x)).nth(i) {
            let (lifes, types) = bind.parts();
            nodes.extend(lifes.into_iter().map(Node::Life));
            types.iter().for_each(|x| x.copy(&mut nodes));
        }
        nodes[0] = Node::Type { of: Of::Item { it, args }, nodes: nodes.len() as u32 };
        let tree = Some(Tree { nodes: nodes.into(), from: 0 });
        self.trees.whose = Some(Whose { ty, tree, names: is.whose.names.clone() });
    }
    /// The lifetime at the cursor is read.
    pub(super) fn said_life(&mut self) {
        let name = self.t().payload();
        self.trees.life(Life::called(name));
    }
    /// A path without lifetimes names something with the list `lt`.
    pub(super) fn said_left_out(&mut self, lt: u32) {
        for _ in 0..self.g.lifes_of(lt).len() {
            self.trees.life(Life::LeftOut);
        }
    }
}
/// Where the borrow checker has the lifetimes of signatures and impls from, as long as there are two ways.
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum Reading {
    /// From the trees.
    Trees,
    /// `-C borrowck=text`, for tests: from the text, read again.
    Text,
    /// `-C borrowck=both`, for tests: so, and it is told where the trees differ.
    Both,
}
static READING: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(Reading::Trees as u8);
impl Reading {
    pub fn set(self) {
        READING.store(self as u8, std::sync::atomic::Ordering::Relaxed);
    }
    #[inline]
    pub fn now() -> Self {
        match READING.load(std::sync::atomic::Ordering::Relaxed) {
            0 => Reading::Trees,
            1 => Reading::Text,
            _ => Reading::Both,
        }
    }
}
