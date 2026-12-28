//! What the facts of the pretended language are, and how they are made: all that a round of a build may look at.
use crate::language::units::{Ask, Out, Sig, Val};
use crate::language::{front::*, model::*, solve::*, syntax::*, types::*, units};
use derust_facts::{Asker, FactId, Keeping, Stopped, World};

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum FactKey {
    /// 0: signature, header or import; 1: fields or body; 2: constant.
    Item(ItemId, u8),
    /// Where an implementation stands whose header is `<A as B>::C`.
    Stands(ItemId),
    Name(Key),
    Traits(ItemId),
    Methods(ItemId, Sym),
    /// Which macros of a name are in force at an item, or at a token of its body.
    Textual(ItemId, Option<u32>, Sym),
    Instance(ItemId, Box<[Ty]>),
}
/// Mistakes to plant in this user of the facts. `derust_facts::Mistake` has those of the engine itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slip {
    /// Names that were not found are not recorded.
    NotFound,
    /// Macro definitions in force are not recorded.
    MacrosInForce,
    /// Boxes of implementations are not recorded.
    Boxes,
    /// A line is not recorded.
    Lines,
    /// In tables, an entry stays while something still supports it.
    Support,
    /// That a header is in a ring is not recorded.
    Rings,
    /// What a header asks about is not looked at before the header itself.
    Levels,
}
/// Which implementations there are for a trait and an outermost type; and what types have of their own.
#[derive(Default)]
pub struct Boxes {
    pub of: Map<(Def, Head32), Vec<ItemId>>,
    pub own: Map<Def, Vec<ItemId>>,
    /// Where each is, to take it out again. Only once there are edits.
    pub placed: Map<ItemId, Placed>,
}
/// The trait and the outermost type; and for one without a trait whose own it is.
#[derive(Clone, Copy, PartialEq)]
pub struct Placed {
    pub of: Option<Def>,
    pub head: Head32,
    pub own: Option<Def>,
}
pub struct OpenHeader {
    /// `FactKey::Stands`.
    pub fact: FactId,
    pub of: Option<Def>,
    /// The trait that it asks about.
    pub asks: Def,
}
pub struct Lab {
    pub names: NameWay,
    pub slip: Option<Slip>,
    pub syms: Symbols,
    pub types: Types,
    pub crates: Vec<Option<Box<Crate>>>,
    pub boxes: Boxes,
    /// The implementations whose header does not say where they stand.
    pub open: Map<ItemId, OpenHeader>,
    /// Traits that have such ones and need, for these, all their own implementations.
    pub rings: Set<Def>,
    /// As the last edit left it.
    pub disk: Disk,
}
impl Lab {
    pub fn new(names: NameWay, slip: Option<Slip>) -> Self {
        Lab {
            names,
            slip,
            syms: Symbols::new(),
            types: Types::default(),
            crates: vec![],
            boxes: Boxes::default(),
            open: Map::default(),
            rings: Set::default(),
            disk: Disk::default(),
        }
    }
    pub fn view(&self) -> View<'_> {
        View { crates: &self.crates, me: None }
    }
}

impl World for Lab {
    type Key = FactKey;
    type Value = Out;
    type Notes = Vec<Ty>;

    fn make<'b>(&'b self, key: &'b FactKey, ask: &mut Asker<'_, 'b, Lab>) -> Result<Out, Stopped> {
        let mut a = LabAsk { ask, was_stopped: false };
        let v = self.view();
        let out = match key {
            FactKey::Item(i, 0) if v.item(*i).kind == Kind::Use => units::import(&mut a, *i)?,
            FactKey::Item(i, 0) => units::sig(&mut a, *i)?,
            FactKey::Item(i, 1) if matches!(v.item(*i).kind, Kind::Struct | Kind::Enum | Kind::Union) => {
                units::fields(&mut a, *i)?
            }
            FactKey::Item(i, 1) => units::body(&mut a, *i)?,
            FactKey::Item(i, _) => units::constant(&mut a, *i)?,
            FactKey::Stands(i) => match a.item(*i, 0)? {
                Some(Val::Header(_, of, Some(open))) => units::stands(&mut a, *of, *open)?,
                _ => unreachable!("only an open header has this fact"),
            },
            FactKey::Name(k) => {
                let cell = Solver::settle(&mut Solver::new(v, &self.syms, Lazy { a: &mut a }), |s| s.cell(*k));
                Out { val: Val::Name(cell.into()), msgs: Box::default() }
            }
            FactKey::Traits(m) => units::traits(&mut a, *m)?,
            FactKey::Methods(m, s) => units::methods(&mut a, *m, *s)?,
            FactKey::Textual(i, sub, s) => {
                a.note(q::defs(i.krate(), *s));
                let (defs, stops) = textual(v, *i, *sub, *s);
                Out { val: Val::Textual(defs.into(), stops), msgs: Box::default() }
            }
            // One that is dead and not yet found out may be of a function that is gone.
            FactKey::Instance(i, _) if v.get(*i).is_none() => {
                Out { val: Val::Inst { code: 0, callees: Box::default() }, msgs: Box::default() }
            }
            FactKey::Instance(i, args) => units::instance(&mut a, *i, args)?,
        };
        if a.was_stopped {
            Err(Stopped)
        } else {
            Ok(out)
        }
    }
    fn is_same(old: &Out, new: &Out) -> bool {
        old.val == new.val
    }
    fn has_errors(value: &Out) -> bool {
        !value.msgs.is_empty()
    }
    fn keeping(key: &FactKey) -> Keeping {
        match key {
            FactKey::Item(..) | FactKey::Stands(_) => Keeping::Owner,
            FactKey::Instance(..) => Keeping::Roots,
            _ => Keeping::Readers,
        }
    }
    fn leads_to(value: &Out) -> &[FactId] {
        match &value.val {
            Val::Inst { callees, .. } => callees,
            _ => &[],
        }
    }

    fn hold_key(&mut self, key: &FactKey) {
        if let FactKey::Instance(_, args) = key {
            args.iter().for_each(|t| self.types.hold(*t));
        }
    }
    fn release_key(&mut self, key: &FactKey) {
        if let FactKey::Instance(_, args) = key {
            args.iter().for_each(|t| self.types.release(*t));
        }
    }
    fn hold_value(&mut self, value: &Out) {
        types_of(&value.val, &mut |t| self.types.hold(t));
    }
    fn release_value(&mut self, value: &Out) {
        types_of(&value.val, &mut |t| self.types.release(t));
    }
    fn count_new(&mut self, notes: &Vec<Ty>) {
        notes.iter().for_each(|t| self.types.born(*t));
    }
    fn sweep_new(&mut self, notes: Vec<Ty>) {
        notes.iter().for_each(|t| self.types.sweep(*t));
    }
}
pub fn types_of(value: &Val, f: &mut dyn FnMut(Ty)) {
    match value {
        Val::Stands(t) => t.iter().for_each(|t| f(*t)),
        Val::Sig(s) | Val::Header(s, ..) => s.inputs.iter().chain(&s.output).for_each(|t| f(*t)),
        Val::Fields(fields, _) => fields.iter().for_each(|x| f(x.1)),
        Val::Body { entries, calls, .. } => {
            for entry in entries {
                if let units::Entry::Assoc(t, ..) = entry {
                    f(*t)
                }
            }
            for call in calls {
                match call {
                    units::Call::Item(_, args) => args.iter().for_each(|t| f(*t)),
                    units::Call::Trait(t, ..) => f(*t),
                }
            }
        }
        _ => {}
    }
}

/// The questions of the language, turned into those that the facts know.
struct LabAsk<'x, 'r, 'b> {
    ask: &'x mut Asker<'r, 'b, Lab>,
    /// An answer that has no way to say so was cut short.
    was_stopped: bool,
}
impl<'b> LabAsk<'_, '_, 'b> {
    fn lab(&self) -> &'b Lab {
        self.ask.world()
    }
    fn note_unless(&mut self, slip: Slip, question: Ask32) {
        if self.lab().slip != Some(slip) {
            self.ask.note(question);
        }
    }
    fn item(&mut self, i: ItemId, which: usize) -> Result<Option<&'b Val>, Stopped> {
        let fact = self.lab().view().item(i).facts[which].expect("an item without this fact");
        Ok(self.ask.get(fact)?.map(|out| &out.val))
    }
    /// One that is in no ring.
    fn keyed(&mut self, key: FactKey) -> Result<&'b Val, Stopped> {
        Ok(&self.ask.get_by_key(&key)?.expect("no ring can go through this").val)
    }
}
/// Solving a name as a fact. What is clean already is used; nothing is waited for, so no ring can arise.
struct Lazy<'y, 'x, 'r, 'b> {
    a: &'y mut LabAsk<'x, 'r, 'b>,
}
impl Notes for Lazy<'_, '_, '_, '_> {
    fn note(&mut self, a: Ask32) {
        self.a.ask.note(a)
    }
    fn known(&mut self, k: Key) -> Option<Vec<Cand>> {
        match &self.a.ask.get_if_clean(&FactKey::Name(k))?.val {
            Val::Name(cell) => Some(cell.to_vec()),
            _ => None,
        }
    }
}
struct Plain<'y, 'x, 'r, 'b> {
    a: &'y mut LabAsk<'x, 'r, 'b>,
}
impl Notes for Plain<'_, '_, '_, '_> {
    fn note(&mut self, a: Ask32) {
        self.a.ask.note(a)
    }
    fn known(&mut self, k: Key) -> Option<Vec<Cand>> {
        Some(self.a.cell(k))
    }
    fn targets(&mut self, l: LeafId) -> Option<Vec<ItemId>> {
        if self.a.lab().names == NameWay::Lazy {
            return None;
        }
        let v = self.a.view();
        self.a.ask.note(q::globs(v.item(l.0).scope));
        v.krate(l.0.krate()).glob_targets.get(&l).cloned()
    }
}
impl<'b> Ask<'b> for LabAsk<'_, '_, 'b> {
    fn view(&self) -> View<'b> {
        self.lab().view()
    }
    fn syms(&self) -> &'b Symbols {
        &self.lab().syms
    }
    fn types(&self) -> &'b Types {
        &self.lab().types
    }
    fn note(&mut self, a: Ask32) {
        self.ask.note(a)
    }
    fn place(&mut self, i: ItemId) {
        self.note_unless(Slip::Lines, q::place(i))
    }
    fn cell(&mut self, k: Key) -> Vec<Cand> {
        if self.lab().names == NameWay::Lazy {
            return match self.keyed(FactKey::Name(k)) {
                Ok(Val::Name(cell)) => cell.to_vec(),
                _ => {
                    self.was_stopped = true;
                    vec![]
                }
            };
        }
        let cell = table(self.view(), k);
        if cell.is_empty() {
            self.note_unless(Slip::NotFound, q::cell(k))
        } else {
            self.ask.note(q::cell(k))
        }
        cell
    }
    fn leaf(&mut self, l: LeafId, ns: Ns) -> Vec<Def> {
        let (v, s) = (self.view(), self.syms());
        Solver::new(v, s, Plain { a: self }).leaf(l, ns)
    }
    fn globs(&mut self, m: ItemId) -> Vec<ItemId> {
        let (v, s) = (self.view(), self.syms());
        self.ask.note(q::globs(m));
        let mut out = vec![];
        for leaf in &v.names(m).unwrap().globs {
            out.extend(Solver::new(v, s, Plain { a: &mut *self }).glob(*leaf));
        }
        out.sort();
        out.dedup();
        out
    }
    fn textual(&mut self, at: ItemId, sub: Option<u32>, n: Sym) -> Result<(&'b [ItemId], bool), Stopped> {
        if !self.view().krate(at.krate()).defs.contains_key(&n) {
            self.note_unless(Slip::MacrosInForce, q::defs(at.krate(), n));
            return Ok((&[], false));
        }
        match self.keyed(FactKey::Textual(at, sub, n))? {
            Val::Textual(defs, stops) => Ok((defs, *stops)),
            _ => unreachable!(),
        }
    }
    fn sig(&mut self, i: ItemId) -> Result<Option<&'b Sig>, Stopped> {
        Ok(self.item(i, 0)?.map(|val| match val {
            Val::Sig(s) | Val::Header(s, ..) => s,
            _ => unreachable!(),
        }))
    }
    fn header(&mut self, i: ItemId) -> Result<Option<&'b Sig>, Stopped> {
        self.sig(i)
    }
    fn constant(&mut self, i: ItemId) -> Result<Option<ConstVal>, Stopped> {
        Ok(self.item(i, 2)?.map(|val| match val {
            Val::Const(c, _) => *c,
            _ => unreachable!(),
        }))
    }
    fn fields(&mut self, i: ItemId) -> Result<u64, Stopped> {
        Ok(match self.item(i, 1)? {
            Some(Val::Fields(_, hash)) => *hash,
            _ => 0,
        })
    }
    fn body(&mut self, i: ItemId) -> Result<&'b Val, Stopped> {
        Ok(self.item(i, 1)?.expect("bodies are in no ring"))
    }
    fn traits(&mut self, m: ItemId) -> Result<&'b [ItemId], Stopped> {
        match self.keyed(FactKey::Traits(m))? {
            Val::Traits(t) => Ok(t),
            _ => unreachable!(),
        }
    }
    fn methods(&mut self, m: ItemId, n: Sym) -> Result<&'b [ItemId], Stopped> {
        match self.keyed(FactKey::Methods(m, n))? {
            Val::Methods(t) => Ok(t),
            _ => unreachable!(),
        }
    }
    fn impls(&mut self, t: Def, h: Head32) -> &'b [ItemId] {
        self.note_unless(Slip::Boxes, q::impls(t, h));
        self.lab().boxes.of.get(&(t, h)).map_or(&[], |v| v)
    }
    fn in_ring(&mut self, t: Def) -> bool {
        self.note_unless(Slip::Rings, q::ring(t));
        self.lab().rings.contains(&t)
    }
    fn inherent(&mut self, d: Def, n: Sym) -> Vec<ItemId> {
        self.ask.note(q::inherent(d, n));
        let v = self.view();
        let mut found = vec![];
        for i in self.lab().boxes.own.get(&d).into_iter().flatten() {
            for ns in [Ns::V, Ns::T] {
                found.extend(v.raw((*i, ns, n)).iter().map(|l| l.0));
            }
        }
        found
    }
    fn ty(&mut self, k: TyKind) -> Ty {
        let (t, is_new) = self.lab().types.intern(k);
        if is_new {
            self.ask.notes().push(t);
        }
        t
    }
    fn inst(&mut self, i: ItemId, args: Box<[Ty]>) -> FactId {
        self.ask.lead_to(&FactKey::Instance(i, args))
    }
    fn env(&mut self, n: &str) -> bool {
        self.ask.note(q::env(n));
        self.lab().disk.env.contains_key(n)
    }
    fn file(&mut self, n: &str) -> Option<u64> {
        self.ask.note(q::file(n));
        self.lab().disk.files.get(n).map(|t| text_hash(0, t))
    }
}
